"""Push notifications: a device registers, and each kind of event is sent to it once, on its own
channel, through a fake push service."""

from __future__ import annotations

import asyncio
import subprocess
import sys
from collections.abc import Callable, Iterator
from datetime import datetime, timedelta
from typing import Any

import pytest
from arlesh.server.business_logic.notifier import Notifier
from arlesh.server.ports.push.database_push_store import DatabasePushStore
from arlesh.server.ports.push.push_sender import Delivery, PushSender
from arlesh.server.ports.push.push_store import PushEvent
from arlesh.server.ports.tokens.database_token_store import DatabaseTokenStore
from fastapi.testclient import TestClient

ROOT_ASPECT = "4440ccd1-f5c6-5057-898c-f89df62d6f60"
"""The Domain row a fresh database is seeded with first (id: the v5 of ``domain:1``)."""

Create = Callable[[str, dict[str, Any]], dict[str, Any]]
NewTask = Callable[..., str]
Start = Callable[..., Any]

PHONE_TOKEN = "fcm-token-of-the-phone"

MCP_HEADERS = {"Accept": "application/json, text/event-stream"}


class FakeSender(PushSender):
    """A push service that records what it was asked to send, and answers ``delivery``."""

    def __init__(self, delivery: Delivery = Delivery.accepted) -> None:
        self.delivery = delivery
        self.sent: list[tuple[str, PushEvent]] = []
        self.closed = False

    @property
    def project_id(self) -> str:
        return "fake-project"

    async def send(self, fcm_token: str, event: PushEvent) -> Delivery:
        self.sent.append((fcm_token, event))
        return self.delivery

    async def aclose(self) -> None:
        self.closed = True

    def channels(self, fcm_token: str) -> list[str]:
        """The channel of each message sent to the device holding ``fcm_token``, in order."""
        return [event.channel.value for token, event in self.sent if token == fcm_token]


@pytest.fixture
def sender() -> FakeSender:
    return FakeSender()


@pytest.fixture
def phone(tokens: DatabaseTokenStore) -> dict[str, str]:
    """The headers of the device that registers for push."""
    return {"Authorization": f"Bearer {tokens.add('phone')}"}


@pytest.fixture
def server(start: Start, tokens: DatabaseTokenStore, sender: FakeSender) -> Iterator[TestClient]:
    """The server with a push service, reached as client ``tests``. It stands in for the suite's
    own ``server``, so the fixtures built on that one (``domain``, ``create``) use this."""
    headers = {"Authorization": f"Bearer {tokens.add('tests')}"}
    with TestClient(start(sender=sender), headers=headers) as client:
        yield client


_HOLD_THE_ROOT = """
import sqlite3, sys

with sqlite3.connect(sys.argv[1]) as connection:
    connection.execute(
        "INSERT OR IGNORE INTO mcp_roots (node_kind, node_id) VALUES ('domain', ?)",
        (sys.argv[2],),
    )
    connection.execute(
        "INSERT OR IGNORE INTO agents (name, account, session_uuid, token_sha256, claim_kind, "
        "claim_id, claimed_at, created_at) VALUES ('agent', 'work', 's', 'digest', "
        "'domain', ?, '2026-11-04T09:00:00', '2026-11-04T09:00:00')",
        (sys.argv[2],),
    )
"""


_OPEN_TO_THE_MCP = """
import sqlite3, sys

with sqlite3.connect(sys.argv[1]) as connection:
    connection.execute(
        "INSERT INTO mcp_roots (node_kind, node_id) VALUES ('domain', ?)", (sys.argv[2],)
    )
"""


def open_to_the_mcp(database: Any, domain: str) -> None:
    """Opens ``domain`` to the MCP, from a process of its own, as :func:`set_capacity` does."""
    subprocess.run([sys.executable, "-c", _OPEN_TO_THE_MCP, str(database), domain], check=True)


def set_capacity(client: TestClient, database: Any, at_capacity: bool) -> None:
    """Puts an agent holding the root Aspect at capacity, or back in room: the account's lock."""
    # In a process of its own. The sqlite3 module and the core link two SQLite libraries, and a
    # process's locks are its own: closing one's connection can take the WAL from under the other,
    # which then answers "disk I/O error".
    subprocess.run(
        [sys.executable, "-c", _HOLD_THE_ROOT, str(database), str(ROOT_ASPECT)], check=True
    )
    locked = client.put("/agent-accounts/lock", json={"label": "work", "locked": at_capacity})
    assert locked.status_code == 204, locked.text


def look(client: TestClient) -> int:
    """Has the server's notifier look at the board now, on the server's own loop."""
    notifier = client.app.notifier  # type: ignore[attr-defined]
    return int(client.portal.call(notifier.look))  # type: ignore[union-attr]


def mcp_session(client: TestClient, connect_token: str) -> str:
    """Opens an MCP session as an agent's client would."""
    initialize = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": {"name": "pytest", "version": "0"},
        },
    }
    headers = {**MCP_HEADERS, "Authorization": f"Bearer {connect_token}"}
    response = client.post("/mcp", json=initialize, headers=headers)
    assert response.status_code == 200, response.text
    return str(response.headers["mcp-session-id"])


def mcp_call(
    client: TestClient, connect_token: str, session: str, tool: str, **arguments: Any
) -> dict[str, Any]:
    """One MCP tool call over ``session``."""
    body = {
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    }
    headers = {
        **MCP_HEADERS,
        "Authorization": f"Bearer {connect_token}",
        "Mcp-Session-Id": session,
    }
    response = client.post("/mcp", json=body, headers=headers)
    assert response.status_code == 200, response.text
    answer: dict[str, Any] = response.json()
    return answer


def revision(client: TestClient) -> int:
    """The board's revision as the server stands at."""
    return int(client.get("/health").headers["x-arlesh-revision"])


def look_since(client: TestClient, seen: int) -> int:
    """Has the notifier look at the board as it does after the writes since revision ``seen``:
    it knows who made them."""
    notifier = client.app.notifier  # type: ignore[attr-defined]
    return int(client.portal.call(notifier.look_since, seen))  # type: ignore[union-attr]


def register(client: TestClient, phone: dict[str, str], token: str = PHONE_TOKEN) -> Any:
    return client.put("/devices/current/push", json={"fcm_token": token}, headers=phone)


def domain_of(client: TestClient) -> str:
    """A Domain under the root Aspect."""
    created = client.post(
        "/domains", json={"title": "Home", "subtype": "domain", "parent_id": ROOT_ASPECT}
    )
    assert created.status_code == 201, created.text
    return str(created.json()["id"])


def ask(client: TestClient, parent: str, title: str = "Which one?") -> str:
    """An agent's Task under ``parent``, with a question open on it."""
    return ask_wait(client, parent, title)[0]


def ask_wait(client: TestClient, parent: str, title: str = "Which one?") -> tuple[str, str]:
    """An agent's Task under ``parent``, with a question open on it: the Task's and the
    question's ids."""
    task = client.post(
        "/tasks",
        json={
            "title": "Pick a name",
            "parent_type": "domain",
            "parent_id": parent,
            "agentic": "yes",
            "status": {"kind": "agentic", "status": "on_agent"},
        },
    )
    assert task.status_code == 201, task.text
    wait = client.post(
        "/waits",
        json={
            "title": title,
            "parent_type": "task",
            "parent_id": task.json()["id"],
            "agentic": True,
            "question": True,
        },
    )
    assert wait.status_code == 201, wait.text
    return str(task.json()["id"]), str(wait.json()["id"])


def test_the_server_says_whether_it_can_push(server: TestClient) -> None:
    assert server.get("/push").json() == {"enabled": True, "project_id": "fake-project"}


def test_a_server_without_credentials_says_so(start: Start, tokens: DatabaseTokenStore) -> None:
    headers = {"Authorization": f"Bearer {tokens.add('tests')}"}
    with TestClient(start(), headers=headers) as bare:
        assert bare.get("/push").json() == {"enabled": False}


def test_a_device_registers_and_unregisters(server: TestClient, phone: dict[str, str]) -> None:
    assert register(server, phone).json() == {"new": True}
    assert register(server, phone, "rotated").json() == {"new": False}
    listed = {device["name"]: device["push"] for device in server.get("/devices").json()}
    assert listed == {"phone": True, "tests": False}

    assert server.delete("/devices/current/push", headers=phone).status_code == 204

    assert server.get("/devices").json()[0]["push"] is False


def test_revoking_a_device_takes_its_push_registration_with_it(
    server: TestClient, phone: dict[str, str], server_db: Any
) -> None:
    register(server, phone)

    assert server.delete("/devices/phone").status_code == 204

    assert DatabasePushStore(server_db).devices() == []


def test_without_credentials_the_server_takes_registrations_and_sends_nothing(
    start: Start, tokens: DatabaseTokenStore, phone: dict[str, str]
) -> None:
    headers = {"Authorization": f"Bearer {tokens.add('tests')}"}
    with TestClient(start(), headers=headers) as bare:
        assert register(bare, phone).status_code == 200
        ask(bare, domain_of(bare))

        assert look(bare) == 0


def test_each_of_the_five_events_is_one_notification_on_its_own_channel(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str, server_db: Any
) -> None:
    register(server, phone)

    task = ask(server, domain)
    look(server)
    question = sender.sent[0][1]
    assert (question.task, question.title) == (f"task-{task}", "Pick a name")

    set_capacity(server, server_db, True)
    look(server)
    set_capacity(server, server_db, False)
    look(server)

    morning = {"kind": "part_of_day", "date": "2020-01-01", "part": "morning"}
    late = server.post(
        "/tasks",
        json={
            "title": "Late",
            "parent_type": "domain",
            "parent_id": domain,
            "time_scope": {"start_id": morning, "end_id": morning},
        },
    )
    assert late.status_code == 201, late.text
    look(server)

    waiting = server.post(
        "/tasks", json={"title": "Wait for Ana", "parent_type": "domain", "parent_id": domain}
    ).json()["id"]
    server.post(
        "/waits",
        json={
            "title": "Reply",
            "parent_type": "task",
            "parent_id": waiting,
            "check_every": {"n": 1, "kind": "day"},
            "check_starting": (datetime.now() - timedelta(seconds=1)).isoformat(timespec="seconds"),
        },
    )
    look(server)

    assert sender.channels(PHONE_TOKEN) == [
        "agent_question",
        "capacity_locked",
        "capacity_cleared",
        "task_overdue",
        "task_generated",
    ]


def test_an_agent_at_capacity_is_told_when_it_starts_and_when_it_ends(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    register(server, phone)

    set_capacity(server, server_db, True)
    look(server)
    set_capacity(server, server_db, False)
    look(server)

    assert sender.channels(PHONE_TOKEN) == ["capacity_locked", "capacity_cleared"]


def test_a_generated_task_is_told_when_a_check_falls_due(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    register(server, phone)
    task = server.post(
        "/tasks", json={"title": "Wait for Ana", "parent_type": "domain", "parent_id": domain}
    ).json()["id"]
    server.post(
        "/waits",
        json={
            "title": "Reply",
            "parent_type": "task",
            "parent_id": task,
            "check_every": {"n": 1, "kind": "day"},
            "check_starting": "2020-01-01T09:00:00",
        },
    )

    look(server)

    assert "task_generated" in sender.channels(PHONE_TOKEN)
    assert sender.channels(PHONE_TOKEN).count("task_generated") == 1


def test_what_was_sent_is_not_sent_again(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    register(server, phone)
    ask(server, domain)

    look(server)
    look(server)
    look(server)

    assert len(sender.sent) == 1


def test_a_restart_does_not_send_again(
    start: Start,
    tokens: DatabaseTokenStore,
    phone: dict[str, str],
    sender: FakeSender,
) -> None:
    headers = {"Authorization": f"Bearer {tokens.add('tests')}"}
    with TestClient(start(sender=sender), headers=headers) as first:
        register(first, phone)
        ask(first, domain_of(first))
        look(first)
    assert len(sender.sent) == 1

    after = FakeSender()
    with TestClient(start(sender=after), headers=headers) as second:
        look(second)

    assert after.sent == []


def test_a_device_that_registers_hears_nothing_of_what_was_already_so(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    ask(server, domain)

    register(server, phone)
    look(server)

    assert sender.sent == []


def test_a_token_the_push_service_no_longer_knows_is_dropped(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    register(server, phone)
    sender.delivery = Delivery.unregistered

    set_capacity(server, server_db, True)
    look(server)

    assert DatabasePushStore(server_db).devices() == []


def test_a_failed_send_is_tried_again_at_the_next_look(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    register(server, phone)
    set_capacity(server, server_db, True)
    sender.delivery = Delivery.failed
    assert look(server) == 0

    sender.delivery = Delivery.accepted
    assert look(server) == 1

    assert sender.channels(PHONE_TOKEN) == ["capacity_locked", "capacity_locked"]


def test_the_notifier_is_the_one_the_server_built(server: TestClient) -> None:
    assert isinstance(server.app.notifier, Notifier)  # type: ignore[attr-defined]
    assert asyncio.iscoroutinefunction(server.app.notifier.look)  # type: ignore[attr-defined]


def test_locking_an_account_by_hand_pushes_nothing(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    register(server, phone)
    seen = revision(server)

    set_capacity(server, server_db, True)
    look_since(server, seen)
    look(server)

    assert sender.sent == []


def test_what_the_phone_does_itself_is_not_pushed_to_the_phone(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    register(server, phone)
    set_capacity(server, server_db, False)
    seen = revision(server)

    locked = server.put(
        "/agent-accounts/lock", json={"label": "work", "locked": True}, headers=phone
    )
    look_since(server, seen)

    assert locked.status_code == 204, locked.text
    assert sender.sent == []


def test_undoing_the_release_of_a_question_does_not_push_it_again(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    register(server, phone)
    _, wait = ask_wait(server, domain)
    look(server)
    assert sender.channels(PHONE_TOKEN) == ["agent_question"]
    server.put(f"/waits/{wait}/draft", json={"answer": "yes"})
    sent = server.post("/drafts/send", json={"shown": [wait]})
    assert sent.status_code == 200, sent.text
    look_since(server, 0)
    seen = revision(server)

    undone = server.post("/undo")
    look_since(server, seen)
    look(server)

    assert undone.json() is not None
    assert sender.channels(PHONE_TOKEN) == ["agent_question"]


def test_a_question_an_agent_asks_is_still_pushed(
    server: TestClient,
    phone: dict[str, str],
    sender: FakeSender,
    domain: str,
    connect_token: str,
    server_db: Any,
) -> None:
    register(server, phone)
    open_to_the_mcp(server_db, domain)
    pin = server.post("/agents/pins").json()["pin"]
    session = mcp_session(server, connect_token)
    mcp_call(
        server,
        connect_token,
        session,
        "arlesh_agents",
        operation="attach",
        pin=pin,
        session_id="pytest",
        name="writer",
        subtree={"node_type": "domain", "node_id": domain},
    )
    seen = revision(server)

    locked = mcp_call(server, connect_token, session, "arlesh_agents", operation="lock")
    look_since(server, seen)

    assert locked["result"].get("isError") is not True, locked
    assert sender.channels(PHONE_TOKEN) == ["capacity_locked"]


# ----- A notification's buttons -----


def press(client: TestClient, headers: dict[str, str], **body: Any) -> dict[str, Any]:
    answered = client.post("/push/actions", json=body, headers=headers)
    assert answered.status_code == 200, answered.text
    outcome: dict[str, Any] = answered.json()
    return outcome


def test_a_press_needs_a_device_token(server: TestClient) -> None:
    refused = server.post(
        "/push/actions", json={"key": "capacity", "action": "unlock"}, headers={"Authorization": ""}
    )

    assert refused.status_code == 401


def test_a_press_writes_once(
    server: TestClient, phone: dict[str, str], domain: str, new_task: NewTask
) -> None:
    task = new_task(domain, title="Call")
    key = f"overdue:{task}"
    stale = press(server, phone, key=key, action="done", basis="stale")
    assert stale["outcome"] == "changed"

    basis = stale["offer"]["basis"]
    first = press(server, phone, key=key, action="done", basis=basis)
    again = press(server, phone, key=key, action="done", basis=basis)

    assert (first["outcome"], again["outcome"]) == ("done", "already")
    assert server.get(f"/tasks/{task}").json()["task"]["status"]["status"] == "done"


def test_a_press_is_the_users_own_write_and_notifies_nobody(
    server: TestClient, phone: dict[str, str], sender: FakeSender, server_db: Any
) -> None:
    set_capacity(server, server_db, True)
    register(server, phone)
    basis = press(server, phone, key="capacity", action="unlock", basis="stale")["offer"]["basis"]
    seen = revision(server)

    outcome = press(server, phone, key="capacity", action="unlock", basis=basis)

    assert outcome["outcome"] == "done"
    assert look_since(server, seen) == 0
    assert sender.sent == []


def test_a_press_is_one_step_of_the_pressing_devices_undo(
    server: TestClient, phone: dict[str, str], domain: str, new_task: NewTask
) -> None:
    task = new_task(domain, title="Call")
    key = f"overdue:{task}"
    basis = press(server, phone, key=key, action="done", basis="stale")["offer"]["basis"]
    press(server, phone, key=key, action="done", basis=basis)

    undone = server.post("/undo", headers=phone)

    assert undone.status_code == 200, undone.text
    assert server.get(f"/tasks/{task}").json()["task"]["status"]["status"] == "todo"


# ----- What a device supports, and what it is sent -----


def question_message(
    server: TestClient, phone: dict[str, str], sender: FakeSender, supports: list[str] | None
) -> dict[str, str]:
    """The data of the message an agent's question sends a phone registered with ``supports``."""
    body: dict[str, Any] = {"fcm_token": PHONE_TOKEN}
    if supports is not None:
        body["supports"] = supports
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    ask(server, domain_of(server))
    look(server)
    (sent,) = [event for _, event in sender.sent if event.channel.value == "agent_question"]
    return sent.data()


def test_an_app_without_buttons_is_sent_todays_message(
    server: TestClient, phone: dict[str, str], sender: FakeSender
) -> None:
    data = question_message(server, phone, sender, None)

    assert sorted(data) == ["channel", "tag", "task", "title"]


def test_an_app_with_buttons_is_sent_the_buttons_and_the_question(
    server: TestClient, phone: dict[str, str], sender: FakeSender
) -> None:
    data = question_message(server, phone, sender, ["actions"])

    assert data["actions"] == "reply"
    assert data["kind"] == "question"
    assert data["body"] == "Which one?"


def test_a_field_the_server_does_not_know_is_ignored(
    server: TestClient, phone: dict[str, str]
) -> None:
    body = {"fcm_token": PHONE_TOKEN, "a_later_field": ["x"]}

    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200


# ----- Commitments, and Ask later -----


def waiting_commitment(server: TestClient, phone: dict[str, str], domain: str) -> str:
    """Registers a phone that hears of Commitments, then lays one whose day is over, and answers
    its notification's tag."""
    body = {"fcm_token": PHONE_TOKEN, "supports": ["actions", "commitment_due"]}
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    day = (datetime.now() - timedelta(days=2)).date().isoformat()
    scope = {"kind": "day", "date": day}
    made = server.post(
        "/commitments",
        json={
            "title": "No screens",
            "parent_type": "domain",
            "parent_id": domain,
            "time_scope": {"start_id": scope, "end_id": scope},
        },
    )
    assert made.status_code == 201, made.text
    return f"commitment:{made.json()['id']}"


def test_a_waiting_commitment_is_pushed_once_with_its_buttons(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    tag = waiting_commitment(server, phone, domain)

    look(server)
    look(server)

    (sent,) = [event for _, event in sender.sent if event.channel.value == "commitment_due"]
    assert sent.data()["tag"] == tag
    assert sent.data()["actions"] == "kept,broken,ask_later"


def test_ask_later_is_no_board_write_and_answers_when(
    server: TestClient, phone: dict[str, str], domain: str
) -> None:
    tag = waiting_commitment(server, phone, domain)
    look(server)
    seen = revision(server)

    answered = server.post("/push/reminders", json={"key": tag}, headers=phone)

    assert answered.status_code == 200, answered.text
    assert answered.json()["outcome"] == "done"
    assert answered.json()["note"]["kind"] == "reminder"
    assert revision(server) == seen


def test_ask_later_on_a_judged_commitment_says_it_is_gone(
    server: TestClient, phone: dict[str, str], domain: str
) -> None:
    tag = waiting_commitment(server, phone, domain)
    pressed = press(server, phone, key=tag, action="kept")
    assert pressed["outcome"] == "done", pressed

    answered = server.post("/push/reminders", json={"key": tag}, headers=phone)

    assert answered.json() == {"outcome": "gone", "now": {"what": "judged", "verdict": "kept"}}


def test_a_reminder_needs_a_token(server: TestClient) -> None:
    unsigned = server.post(
        "/push/reminders", json={"key": "commitment:1"}, headers={"Authorization": ""}
    )

    assert unsigned.status_code == 401


# ----- Tasks in progress -----


def test_a_task_the_phone_starts_is_mirrored_and_withdrawn_when_it_is_paused(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    body = {"fcm_token": PHONE_TOKEN, "supports": ["actions", "task_progress"]}
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    made = server.post(
        "/tasks", json={"title": "Ship", "parent_type": "domain", "parent_id": domain}
    )
    seen = revision(server)

    started = server.post(f"/tasks/{made.json()['id']}/status?step=advance", headers=phone)
    look_since(server, seen)

    assert started.status_code == 200, started.text
    (shown,) = [event.data() for _, event in sender.sent]
    assert shown["channel"] == "task_progress"
    assert shown["actions"] == "done,pause"

    paused = press(server, phone, key=shown["tag"], action="pause", basis=shown["basis"])
    look(server)
    look(server)

    assert paused["outcome"] == "done", paused
    assert [event.data() for _, event in sender.sent][1:] == [
        {"channel": "task_progress", "tag": shown["tag"], "withdraw": "1"}
    ]


def test_a_phone_that_lost_its_notifications_is_sent_them_again(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    body = {"fcm_token": PHONE_TOKEN, "supports": ["actions", "task_progress"]}
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    made = server.post(
        "/tasks", json={"title": "Ship", "parent_type": "domain", "parent_id": domain}
    )
    server.post(f"/tasks/{made.json()['id']}/status?step=advance", headers=phone)
    look(server)
    ((_, shown),) = sender.sent

    snoozed = server.post("/push/restore", json={"kept": [shown.key]}, headers=phone)
    look(server)
    lost = server.post("/push/restore", json={"kept": []}, headers=phone)
    look(server)

    assert snoozed.status_code == lost.status_code == 204, lost.text
    assert [event.data() for _, event in sender.sent] == [shown.data(), shown.data()]


# ----- Withdrawal -----


def test_a_question_answered_elsewhere_is_withdrawn_from_the_phone(
    server: TestClient, phone: dict[str, str], sender: FakeSender, domain: str
) -> None:
    body = {"fcm_token": PHONE_TOKEN, "supports": ["actions", "closed_withdrawal"]}
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    _, wait = ask_wait(server, domain)
    look(server)

    server.put(f"/waits/{wait}/draft", json={"answer": "This one"})
    released = server.post("/drafts/send", json={"shown": [wait]})
    look(server)
    look(server)

    assert released.status_code == 200, released.text
    assert [event.data() for _, event in sender.sent][1:] == [
        {"channel": "agent_question", "tag": f"question:{wait}", "withdraw": "1"}
    ]


# ----- Undo on a result -----


def test_undo_takes_back_that_press_once(
    server: TestClient, phone: dict[str, str], domain: str
) -> None:
    body = {"fcm_token": PHONE_TOKEN, "supports": ["actions", "task_progress"]}
    assert server.put("/devices/current/push", json=body, headers=phone).status_code == 200
    made = server.post(
        "/tasks", json={"title": "Ship", "parent_type": "domain", "parent_id": domain}
    )
    seen = revision(server)
    server.post(f"/tasks/{made.json()['id']}/status?step=advance", headers=phone)
    look_since(server, seen)
    tag = f"progress:{made.json()['id']}"
    offered = press(server, phone, key=tag, action="done", basis="stale")["offer"]
    done = press(server, phone, key=tag, action="done", basis=offered["basis"])

    undo = {"key": tag, "step": done["step"]}
    first = server.post("/push/undo", json=undo, headers=phone)
    second = server.post("/push/undo", json=undo, headers=phone)

    assert first.json() == {"outcome": "undone"}, first.text
    assert second.json() == {"outcome": "already"}
    stored = server.get(f"/tasks/{made.json()['id']}").json()["task"]["status"]
    assert stored["status"] == "in_progress"


def test_undo_of_ask_later_cancels_the_reminder(
    server: TestClient, phone: dict[str, str], domain: str
) -> None:
    tag = waiting_commitment(server, phone, domain)
    look(server)
    server.post("/push/reminders", json={"key": tag}, headers=phone)

    cancelled = server.post("/push/undo", json={"key": tag}, headers=phone)

    assert cancelled.json() == {"outcome": "undone"}


def test_undo_needs_a_token(server: TestClient) -> None:
    unsigned = server.post(
        "/push/undo", json={"key": "commitment:1"}, headers={"Authorization": ""}
    )

    assert unsigned.status_code == 401

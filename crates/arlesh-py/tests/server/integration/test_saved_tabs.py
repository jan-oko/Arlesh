"""Saved Tabs over the API: the four writes, the refusal of a stale update, the change event and
the Undo Journal, which they are left off."""

from __future__ import annotations

import uuid
from collections.abc import Callable
from typing import Any

import httpx
from arlesh.server.ports.tokens.database_token_store import DatabaseTokenStore
from fastapi.testclient import TestClient

from tests.server.integration.live_stream import follow

NewTask = Callable[..., str]


def _tab(name: str) -> dict[str, Any]:
    return {"id": str(uuid.uuid4()), "name": name, "place": None, "setup": "{}"}


def _names(server: TestClient) -> list[str]:
    board = server.get("/board", params={"now": "2026-01-01T00:00:00"}).json()
    return [tab["name"] for tab in board["saved_tabs"]]


def _save(server: TestClient, name: str) -> dict[str, Any]:
    saved = server.post("/saved-tabs", json=_tab(name))
    assert saved.status_code == 201, saved.text
    body: dict[str, Any] = saved.json()
    return body


def test_a_tab_is_saved_once_renamed_moved_and_deleted(server: TestClient) -> None:
    work = _save(server, "Work")
    home = _save(server, "Home")
    again = server.post("/saved-tabs", json={**_tab("Again"), "id": work["id"]})

    renamed = server.patch(f"/saved-tabs/{home['id']}", json=_tab("House"))
    moved = server.post(f"/saved-tabs/{home['id']}/move", json={"before": work["id"]})
    ordered = _names(server)
    deleted = server.delete(f"/saved-tabs/{work['id']}")

    assert again.json()["name"] == "Work"
    assert renamed.status_code == 200, renamed.text
    assert moved.status_code == 204, moved.text
    assert ordered == ["House", "Work"]
    assert deleted.status_code == 204
    assert _names(server) == ["House"]


def test_an_update_that_expects_what_is_no_longer_there_is_refused(server: TestClient) -> None:
    work = _save(server, "Work")
    stale = {"name": "Older", "place": None, "setup": "{}"}

    refused = server.patch(
        f"/saved-tabs/{work['id']}",
        json={"name": "Mine", "place": None, "setup": "{}", "expected": stale},
    )

    assert refused.status_code >= 400
    assert refused.json()["details"]["reason"] == "changed_since"
    assert _names(server) == ["Work"]


def test_saved_tab_writes_are_no_undo_step(
    server: TestClient, domain: str, new_task: NewTask
) -> None:
    task = new_task(domain)
    before = server.get("/undo").json()

    work = _save(server, "Work")
    server.delete(f"/saved-tabs/{work['id']}")
    _save(server, "Home")

    assert server.get("/undo").json() == before
    server.post("/undo")
    assert server.get(f"/tasks/{task}").status_code == 404
    assert _names(server) == ["Home"]


def test_a_second_device_hears_of_a_saved_tab(live: str, tokens: DatabaseTokenStore) -> None:
    desktop = tokens.add("desktop")
    phone = tokens.add("phone")
    stream = follow(live, desktop)
    assert stream.connected.wait(20)
    stream.heads.get(timeout=10)

    saved = httpx.post(
        f"{live}/saved-tabs",
        json=_tab("From the phone"),
        headers={"Authorization": f"Bearer {phone}"},
    )

    assert saved.status_code == 201, saved.text
    entries = dict(stream.next_change()["changes"]["saved_tabs"]["set"])
    assert entries[f"saved-{saved.json()['id']}"]["name"] == "From the phone"

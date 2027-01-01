"""The push store port: which devices are registered for push, and what each was told."""

from __future__ import annotations

from abc import ABC, abstractmethod
from datetime import datetime
from enum import StrEnum

from pydantic import BaseModel

from arlesh.models import ActOutcome, UndoOutcome

WITHDRAWALS = frozenset({"withdraw", "settled"})
"""The values of an event that takes a notification down, as the core marks it: ``settled`` keeps
its record."""

NEW_AND_OVERDUE = frozenset({"with_new", "with_new_begun"})
"""The values of an Overdue event that stands for "New task" too, as the core marks it."""


class Channel(StrEnum):
    """The kind of event a notification tells of. Each is one Android notification channel of the
    same id, which the user switches on or off in the system settings."""

    agent_question = "agent_question"
    task_overdue = "task_overdue"
    task_generated = "task_generated"
    capacity_locked = "capacity_locked"
    capacity_cleared = "capacity_cleared"
    commitment_due = "commitment_due"
    task_progress = "task_progress"


class ChangeOrigin(StrEnum):
    """Who caused what happened on the board since the last look. The user's own changes are
    pushed to nobody; an agent's, and time's, are."""

    user = "user"
    agent = "agent"
    time = "time"


class PushDevice(BaseModel):
    """A device registered for push."""

    client: str
    """The device's client name: the one its bearer token carries."""
    fcm_token: str


class PushEvent(BaseModel):
    """One notification owed to a device: a fact that became true on the board."""

    key: str
    """The fact's key, also the notification's tag on the phone."""
    value: str
    """What is recorded under the key once the event is sent."""
    channel: Channel
    task: str | None = None
    """The Task it is about, keyed as the board keys it (``task-12``): what a tap opens."""
    title: str | None = None
    """The Task's title."""
    actions: list[str] = []
    """The buttons the notification offers, in order. Empty, as the rest below, for a device
    whose app draws none; the core decides them and cuts the text to fit."""
    basis: str | None = None
    """The state the buttons were drawn for, which a press sends back."""
    kind: str | None = None
    """``question`` or ``review``, on an agent's wait."""
    merges: bool = False
    """Whether the review links a pull request."""
    body: str | None = None
    """The question's or review's text."""
    cut: bool = False
    """Whether that text was cut to fit."""

    @property
    def withdraws(self) -> bool:
        """Whether this takes a notification down and shows nothing."""
        return self.value in WITHDRAWALS

    def data(self) -> dict[str, str]:
        """The event as an FCM data message's fields, which are all strings."""
        data = {"channel": self.channel.value, "tag": self.key}
        if self.withdraws:
            return {**data, "withdraw": "1"}
        if self.task is not None:
            data["task"] = self.task
        if self.title is not None:
            data["title"] = self.title
        if self.actions:
            data["actions"] = ",".join(self.actions)
        if self.basis is not None:
            data["basis"] = self.basis
        if self.kind is not None:
            data["kind"] = self.kind
        if self.merges:
            data["merges"] = "1"
        if self.body is not None:
            data["body"] = self.body
        if self.cut:
            data["cut"] = "1"
        if self.value in NEW_AND_OVERDUE:
            data["also_new"] = "1"
        return data


class DevicePlan(BaseModel):
    """A device, and what it is owed."""

    device: PushDevice
    events: list[PushEvent]


class SentEntry(BaseModel):
    """A fact recorded as notified."""

    key: str
    value: str = ""


class PushStore(ABC):
    """Registered devices, and the record of what each was told. Calls block: run them off the
    event loop."""

    @abstractmethod
    def register(
        self,
        client: str,
        fcm_token: str,
        *,
        supports: list[str] | None = None,
        now: datetime | None = None,
    ) -> bool:
        """Registers ``client``'s FCM token, replacing its last, and answers whether the device is
        new. A new device is taken to have been told everything already true on the board.
        ``supports`` is what its app understands, replaced by every registration."""

    @abstractmethod
    def unregister(self, client: str) -> bool:
        """Removes ``client``'s registration and record. Answers whether it had one."""

    @abstractmethod
    def restore(self, client: str, kept: list[str], *, now: datetime | None = None) -> None:
        """``client``'s phone is missing notifications: it shows, or has snoozed, only the Tasks in
        progress ``kept`` names. The others still in progress are owed to it again."""

    @abstractmethod
    def devices(self) -> list[PushDevice]:
        """Every registered device."""

    @abstractmethod
    def plan(
        self,
        *,
        origin: ChangeOrigin = ChangeOrigin.time,
        looked_at: datetime | None = None,
        now: datetime | None = None,
    ) -> list[DevicePlan]:
        """What each device is owed at ``now`` (the local clock by default), from the board
        derived by the core's rules, after changes caused by ``origin``. A device owed nothing is
        left out. After the user's own changes every device is owed nothing: what they made true
        is recorded as told. A Commitment that came due since ``looked_at``, the last look, is
        owed all the same: time asked for it."""

    @abstractmethod
    def remind(
        self, client: str, key: str, *, minutes: int | None = None, now: datetime | None = None
    ) -> ActOutcome:
        """**Ask later**: puts the Commitment ``key`` names off for ``client`` for ``minutes``,
        its snooze time (an hour when left out or out of range), or says why it is no longer
        waiting. It writes the push record only, never the board."""

    @abstractmethod
    def cancel_reminder(self, client: str, key: str, *, now: datetime | None = None) -> UndoOutcome:
        """**Undo** of **Ask later**: no reminder comes for ``key``."""

    @abstractmethod
    def record(self, client: str, entries: list[SentEntry], *, now: datetime | None = None) -> None:
        """Records that ``client`` was told ``entries``."""

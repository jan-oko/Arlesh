"""``/push`` and ``/devices/current/push``: a device registers its FCM token, so the server can
notify it. See ``docs/spec/notifications.md``."""

from __future__ import annotations

from contextvars import ContextVar

from fastapi import APIRouter
from pydantic import BaseModel, Field

from arlesh.models import ActOutcome, ActRequest, UndoOutcome
from arlesh.server.business_logic.board import Board
from arlesh.server.business_logic.notifier import Notifier
from arlesh.server.entrypoints.fastapi.exception_handling.exception_handlers import (
    ERROR_RESPONSES,
)
from arlesh.server.entrypoints.fastapi.routers.base import WireRoute


class PushState(BaseModel):
    """Whether the server can push."""

    enabled: bool
    """Whether it has FCM credentials. Registering works either way; nothing is sent without."""
    project_id: str | None = None
    """The Firebase project it sends from, when enabled."""


class PushRegistration(BaseModel):
    """What a device registers."""

    fcm_token: str = Field(min_length=1, max_length=4096)
    """The device's FCM registration token."""
    supports: list[str] = Field(default_factory=list, max_length=16)
    """What the installed app understands of a message: ``actions``, ``commitment_due``,
    ``task_progress``, ``closed_withdrawal``, ``new_or_overdue``. Left out, as an app without buttons leaves it, it is
    empty."""


class Reminder(BaseModel):
    """What **Ask later** is pressed on."""

    key: str = Field(min_length=1, max_length=200)
    """The notification's tag."""
    minutes: int | None = Field(default=None, ge=0, le=100_000)
    """The device's snooze time. Left out, as an older app leaves it, or outside 5 to 1440, it
    is an hour."""


class PressUndo(BaseModel):
    """What **Undo** is pressed on."""

    key: str = Field(min_length=1, max_length=200)
    """The notification's tag."""
    step: str | None = Field(default=None, max_length=64)
    """The step the press named. Left out, what is undone is an **Ask later**, which wrote
    nothing on the board."""


class Restore(BaseModel):
    """What a phone that lost notifications still has."""

    kept: list[str] = Field(max_length=2000)
    """The tags of the Tasks in progress it shows, or has snoozed."""


class Registered(BaseModel):
    """What registering answers."""

    new: bool
    """Whether the device had no registration before. A new one hears only of what happens after."""


class PushRouter(APIRouter):
    """The push routes, behind the bearer token: a device registers under its own client, and
    presses a notification's button as that client."""

    def __init__(self, notifier: Notifier, board: Board, client_context: ContextVar[str]) -> None:
        super().__init__(tags=["push"], responses=ERROR_RESPONSES, route_class=WireRoute)
        self._notifier = notifier
        self._board = board
        self._client = client_context
        self.get("/push")(self._state)
        self.put("/devices/current/push")(self._register)
        self.delete("/devices/current/push", status_code=204)(self._unregister)
        self.post("/push/actions")(self._act)
        self.post("/push/reminders")(self._remind)
        self.post("/push/undo")(self._undo)
        self.post("/push/restore", status_code=204)(self._restore)

    async def _state(self) -> PushState:
        """Whether this server can push, and from which Firebase project."""
        return PushState(enabled=self._notifier.enabled, project_id=self._notifier.project_id)

    async def _register(self, body: PushRegistration) -> Registered:
        """Registers the asking device's FCM token, replacing its last."""
        new = await self._notifier.register(self._client.get(), body.fcm_token, body.supports)
        return Registered(new=new)

    async def _unregister(self) -> None:
        """Drops the asking device's registration; it is sent nothing more."""
        await self._notifier.unregister(self._client.get())

    async def _restore(self, body: Restore) -> None:
        """The asking phone is missing notifications, to a restart, an update, a force stop or a
        snooze that ended: every Task still in progress that it does not list is sent again."""
        await self._notifier.restore(self._client.get(), body.kept)

    async def _act(self, body: ActRequest) -> ActOutcome:
        """Presses a notification's button: one checked write, one step of the asking device's
        undo history. Every outcome, a refusal included, is a ``200`` naming itself."""
        writer = await self._board.writer(self._client.get())
        return await writer.act_push(body)

    async def _remind(self, body: Reminder) -> ActOutcome:
        """**Ask later**: asks the asking device about a Commitment again after its snooze time.
        Nothing on the board is written."""
        return await self._notifier.remind(self._client.get(), body.key, body.minutes)

    async def _undo(self, body: PressUndo) -> UndoOutcome:
        """**Undo** on a notification's result: takes back exactly that press, or says it has
        changed since."""
        if body.step is None:
            return await self._notifier.cancel_reminder(self._client.get(), body.key)
        writer = await self._board.writer(self._client.get())
        return await writer.undo_press(body.step)

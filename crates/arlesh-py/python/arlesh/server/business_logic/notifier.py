"""Phone push: look at the board, send what is new, remember what was sent.

A **look** asks the store what each registered device is owed (the core derives the board and
compares it with what the device was told) and sends it. Looks happen:

* shortly after every committed write, so a question, a lock or a deletion is pushed as it
  happens (writes are told apart from time by the board's revision);
* at the scope boundaries (see :mod:`arlesh.server.business_logic.ticks`) and every ``tick``
  seconds, since a Task becomes Overdue and an occurrence appears with no write at all.

A look knows who caused what happened since the one before: the user's own devices (the app or
the phone, undo and redo included), an agent, or time alone. What the user did is pushed to
nobody: it is recorded as told, so it is not owed at a later look either. An agent's changes and
time's are pushed.

What was sent is recorded per device, only once the push service accepted it, so a restart never
sends again what was sent and a message that failed is tried again at the next look. With no
sender, the server takes registrations and sends nothing.
"""

from __future__ import annotations

import asyncio
import contextlib
from collections.abc import Callable
from datetime import datetime

from loguru import logger

from arlesh.models import ActOutcome, UndoOutcome
from arlesh.server.business_logic.board import Board, BoardNotOpen
from arlesh.server.business_logic.ticks import seconds_until_next_look
from arlesh.server.ports.push.push_sender import Delivery, PushSender
from arlesh.server.ports.push.push_store import ChangeOrigin, PushStore, SentEntry

TICK_SECONDS = 300.0
"""The coarse beat of looks that no write and no boundary asked for."""

QUIET_SECONDS = 1.0
"""How long the board must be still after a write before it is looked at, so a burst of writes is
one look."""


class Notifier:
    """Pushes the board's news to the registered devices."""

    def __init__(
        self,
        *,
        board: Board,
        store: PushStore,
        sender: PushSender | None,
        clock: Callable[[], datetime] = datetime.now,
        tick: float = TICK_SECONDS,
        quiet: float = QUIET_SECONDS,
    ) -> None:
        self._board = board
        self._store = store
        self._sender = sender
        self._clock = clock
        self._tick = tick
        self._quiet = quiet
        self._lock = asyncio.Lock()
        self._asked = asyncio.Event()
        """Set when a device is owed a look that no write and no boundary asks for."""
        self._looked_at = clock()
        """When the last look that succeeded was, from the server's start on."""
        self._task: asyncio.Task[None] | None = None

    @property
    def project_id(self) -> str | None:
        """The push project the server sends from, or ``None`` when pushes are off."""
        return self._sender.project_id if self._sender is not None else None

    @property
    def enabled(self) -> bool:
        """Whether the server has credentials to send with."""
        return self._sender is not None

    def start(self) -> None:
        """Starts looking, when there is a sender to send with; says plainly when there is not."""
        if self._sender is None:
            logger.info(
                "Push notifications are off: no ARLESH_FCM_CREDENTIALS_FILE. "
                "Devices may register; nothing is sent"
            )
            return
        logger.info("Push notifications are on", project=self._sender.project_id)
        self._task = asyncio.create_task(self._run())

    async def stop(self) -> None:
        """Stops looking and releases the sender."""
        if self._task is not None:
            self._task.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await self._task
            self._task = None
        if self._sender is not None:
            await self._sender.aclose()

    async def register(
        self, client: str, fcm_token: str, supports: list[str] | None = None
    ) -> bool:
        """Registers a device's FCM token, and answers whether the device is new. Serialised with
        the looks, so a look never sees a device half registered."""
        async with self._lock:
            return await asyncio.to_thread(
                self._store.register, client, fcm_token, supports=supports, now=self._clock()
            )

    async def unregister(self, client: str) -> bool:
        """Drops a device's registration, and answers whether it had one."""
        async with self._lock:
            return await asyncio.to_thread(self._store.unregister, client)

    async def restore(self, client: str, kept: list[str]) -> None:
        """One device lost notifications: forgets what it no longer has and asks for a look,
        which sends it again. The look is the loop's own, so it still knows who wrote what."""
        async with self._lock:
            await asyncio.to_thread(self._store.restore, client, kept, now=self._clock())
        self._asked.set()

    async def remind(self, client: str, key: str, minutes: int | None = None) -> ActOutcome:
        """**Ask later** for one device. Serialised with the looks, so a look never overwrites
        the record it makes."""
        async with self._lock:
            return await asyncio.to_thread(
                self._store.remind, client, key, minutes=minutes, now=self._clock()
            )

    async def cancel_reminder(self, client: str, key: str) -> UndoOutcome:
        """**Undo** of **Ask later**, serialised with the looks as the reminder was."""
        async with self._lock:
            return await asyncio.to_thread(
                self._store.cancel_reminder, client, key, now=self._clock()
            )

    async def look_since(self, seen: int) -> int:
        """Looks at the board after the writes since revision ``seen``, whoever made them."""
        origin = self._board.origin_between(seen, self._board.revision)
        return await self.look(origin)

    async def look(self, origin: ChangeOrigin = ChangeOrigin.time) -> int:
        """Sends every device what it is owed after changes caused by ``origin``, and answers how
        many messages were accepted. Nothing is sent after the user's own changes."""
        if self._sender is None:
            return 0
        async with self._lock:
            now = self._clock()
            plans = await asyncio.to_thread(
                self._store.plan, origin=origin, looked_at=self._looked_at, now=now
            )
            accepted = 0
            for plan in plans:
                told: list[SentEntry] = []
                for event in plan.events:
                    delivery = await self._sender.send(plan.device.fcm_token, event)
                    if delivery is Delivery.accepted:
                        told.append(SentEntry(key=event.key, value=event.value))
                    elif delivery is Delivery.unregistered:
                        logger.info(
                            "Dropping a push token FCM no longer knows", device=plan.device.client
                        )
                        await asyncio.to_thread(self._store.unregister, plan.device.client)
                        told.clear()
                        break
                if told:
                    await asyncio.to_thread(
                        self._store.record, plan.device.client, told, now=self._clock()
                    )
                    accepted += len(told)
            self._looked_at = now
            return accepted

    async def _run(self) -> None:
        seen = await self._revision()
        reached = seen
        while True:
            origin = self._board.origin_between(seen, reached)
            try:
                await self.look(origin)
                seen = reached
            except Exception:
                # `seen` stays where it was, so the retry still knows who wrote what this look
                # has not yet told.
                logger.exception("A look at the board for pushes failed")
            reached = await self._wait(seen)

    async def _revision(self) -> int:
        while True:
            try:
                return self._board.revision
            except BoardNotOpen:
                await asyncio.sleep(0.1)

    async def _wait(self, seen: int) -> int:
        """Waits for a write, for time or for a device's asking, and answers the revision to look
        at."""
        timeout = seconds_until_next_look(self._clock(), self._tick)
        change = asyncio.ensure_future(self._board.reader.next_change(seen))
        asked = asyncio.ensure_future(self._asked.wait())
        try:
            done, _ = await asyncio.wait(
                {change, asked}, timeout=timeout, return_when=asyncio.FIRST_COMPLETED
            )
        finally:
            for waiting in (change, asked):
                if not waiting.done():
                    waiting.cancel()
        self._asked.clear()
        if not done:
            return seen
        # Let a burst of writes settle: the look is of the board as it stands after them.
        await asyncio.sleep(self._quiet)
        return self._board.revision

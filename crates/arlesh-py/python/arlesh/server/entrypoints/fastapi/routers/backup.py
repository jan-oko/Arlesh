"""``GET /backup``: a consistent snapshot of the database, for the administrator.

Open without a device token and guarded by its own secret, ``ARLESH_BACKUP_TOKEN``: a paired
device's token does not grant it. Without that secret configured the route does not exist.

The snapshot is taken by the core's own SQLite (``VACUUM INTO`` over a read-only connection to
the configured file): writers are not blocked, and nothing is ever written to the live database.
It goes into a temporary file that is streamed and then deleted.

The server process must never open the live database with a second library, such as Python's
``sqlite3``, nor open and close it as a plain file: SQLite's locks are POSIX locks, which belong
to the process, so closing any such descriptor drops the core's locks too.
"""

from __future__ import annotations

import asyncio
import hmac
import os
import tempfile
from datetime import UTC, datetime
from pathlib import Path

from fastapi import APIRouter, Request
from starlette.responses import FileResponse
from starlette.types import Receive, Scope, Send

from arlesh import _native
from arlesh.errors import from_native
from arlesh.server.entrypoints.fastapi.exceptions import AuthenticationFailed
from arlesh.server.entrypoints.fastapi.rate_limit import RateLimiter

MEDIA_TYPE = "application/vnd.sqlite3"
ATTEMPTS_PER_WINDOW = 20
WINDOW_SECONDS = 600.0


async def snapshot(source: Path, target: Path) -> None:
    """Copies the database at ``source`` to ``target`` as of one moment. The copy is a plain
    (non-WAL) file, whole in itself.

    A cancelled request still waits for the copy to end before the cancellation goes on: the core
    would carry on writing ``target`` after the caller had removed it.
    """
    copying = asyncio.ensure_future(_native.snapshot_database(source, target))
    try:
        await asyncio.shield(copying)
    except _native.NativeError as error:
        raise from_native(error) from None
    except asyncio.CancelledError:
        await asyncio.wait([copying])
        raise


def _remove(path: Path) -> None:
    for suffix in ("", "-wal", "-shm", "-journal"):
        path.with_name(path.name + suffix).unlink(missing_ok=True)


class _SnapshotResponse(FileResponse):
    """Streams a snapshot and deletes it, however the streaming ends."""

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        try:
            await super().__call__(scope, receive, send)
        finally:
            _remove(Path(self.path))


class BackupRouter(APIRouter):
    """``/backup``, present only when a backup token is configured."""

    def __init__(self, database: Path, token: str) -> None:
        super().__init__(tags=["backup"])
        self._database = database
        self._token = token.encode()
        self._limiter = RateLimiter(ATTEMPTS_PER_WINDOW, WINDOW_SECONDS)
        self.get("", response_class=FileResponse, summary="A snapshot of the database")(self._get)

    async def _get(self, request: Request) -> FileResponse:
        """Streams a consistent SQLite copy of the database. ``Authorization: Bearer
        <ARLESH_BACKUP_TOKEN>``; anything else is 401."""
        self._admit(request)
        descriptor, name = tempfile.mkstemp(prefix="arlesh-backup-", suffix=".db")
        os.close(descriptor)
        target = Path(name)
        try:
            await snapshot(self._database, target)
        except BaseException:
            _remove(target)
            raise
        stamp = datetime.now(UTC).strftime("%Y-%m-%d")
        return _SnapshotResponse(target, media_type=MEDIA_TYPE, filename=f"arlesh-{stamp}.db")

    def _admit(self, request: Request) -> None:
        host = request.client.host if request.client is not None else ""
        self._limiter.hit(host)
        scheme, _, given = request.headers.get("Authorization", "").partition(" ")
        if scheme.lower() != "bearer" or not given:
            raise AuthenticationFailed("missing_token")
        if not hmac.compare_digest(given.strip().encode(), self._token):
            raise AuthenticationFailed("bad_token")

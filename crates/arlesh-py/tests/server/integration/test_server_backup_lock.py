"""``GET /backup`` must not cost the running server its lock on its own database.

POSIX locks belong to the process, so a second SQLite library (Python's ``sqlite3``) closing the
file inside the server drops the core's locks too. The next outside program to open the database
read-write and close it then believes it is the last user, and deletes the write-ahead log the
server is still writing to. Seen only on a real server process, through ``/proc``.
"""

from __future__ import annotations

import os
import socket
import sqlite3
import subprocess
import sys
import time
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

import httpx
import pytest

pytestmark = pytest.mark.skipif(
    not Path("/proc/locks").exists(), reason="reads the locks a process holds from /proc"
)

SECRET = "admin-secret-0123456789"
BALLAST_BYTES = 40_000_000
"""Far more than the sockets between server and client hold, so a download can be left half way."""
SERVE = "from arlesh.server.entrypoints.cli.app import main; main()"
OUTSIDE_VISIT = """
import sqlite3, sys
connection = sqlite3.connect(sys.argv[1])
connection.execute("SELECT count(*) FROM domains").fetchone()
connection.close()
"""


@dataclass(frozen=True)
class RunningServer:
    pid: int
    url: str
    database: Path

    def backup(self) -> httpx.Response:
        return httpx.get(f"{self.url}/backup", headers={"Authorization": f"Bearer {SECRET}"})

    def locks_on_database(self) -> int:
        inode = str(self.database.stat().st_ino)
        held = [line.split() for line in Path("/proc/locks").read_text().splitlines()]
        return sum(
            1 for lock in held if lock[4] == str(self.pid) and lock[5].rsplit(":", 1)[1] == inode
        )

    def open_files(self) -> list[str]:
        links = Path(f"/proc/{self.pid}/fd").iterdir()
        return [os.readlink(link) for link in links if link.is_symlink()]


def _free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port: int = probe.getsockname()[1]
    return port


def _await_listening(process: subprocess.Popen[bytes], url: str) -> None:
    deadline = time.monotonic() + 30
    while True:
        assert process.poll() is None, "the server stopped"
        assert time.monotonic() < deadline, "the server did not start"
        try:
            httpx.get(f"{url}/health")
            return
        except httpx.TransportError:
            time.sleep(0.05)


@pytest.fixture
def scratch(tmp_path: Path) -> Path:
    """The server process's temporary directory, so a test sees what it leaves there."""
    directory = tmp_path / "scratch"
    directory.mkdir()
    return directory


@pytest.fixture
def running(server_db: Path, scratch: Path) -> Iterator[RunningServer]:
    port = _free_port()
    process = subprocess.Popen(
        [sys.executable, "-c", SERVE, "--db", str(server_db), "--port", str(port)],
        env={**os.environ, "ARLESH_BACKUP_TOKEN": SECRET, "TMPDIR": str(scratch)},
    )
    try:
        url = f"http://127.0.0.1:{port}"
        _await_listening(process, url)
        yield RunningServer(process.pid, url, server_db)
    finally:
        process.terminate()
        process.wait(timeout=30)


def test_the_server_keeps_its_lock_through_a_backup(running: RunningServer) -> None:
    assert running.locks_on_database() > 0

    assert running.backup().status_code == 200

    assert running.locks_on_database() > 0


def test_the_wal_outlives_an_outside_visit_after_a_backup(running: RunningServer) -> None:
    assert running.backup().status_code == 200

    subprocess.run([sys.executable, "-c", OUTSIDE_VISIT, str(running.database)], check=True)

    wal = running.database.resolve().with_name(running.database.name + "-wal")
    assert wal.exists()
    deleted = f"{wal} (deleted)"
    assert deleted not in running.open_files()


def test_a_client_that_leaves_mid_download_leaves_no_copy_behind(
    running: RunningServer, scratch: Path
) -> None:
    with sqlite3.connect(running.database) as connection:
        connection.execute("CREATE TABLE ballast (bytes BLOB)")
        connection.execute("INSERT INTO ballast VALUES (zeroblob(?))", (BALLAST_BYTES,))
    connection.close()
    headers = {"Authorization": f"Bearer {SECRET}"}

    with httpx.stream("GET", f"{running.url}/backup", headers=headers) as response:
        assert next(response.iter_raw(1024))

    deadline = time.monotonic() + 20
    while list(scratch.iterdir()):
        assert time.monotonic() < deadline, "the copy stayed behind"
        time.sleep(0.05)

"""Saved Tabs (ADR 0023): the tab setups every device shares. The list comes with the board."""

from __future__ import annotations

from arlesh.models import (
    CreateSavedTabRequest,
    MoveSavedTabRequest,
    SavedTab,
    UpdateSavedTabRequest,
)
from arlesh.server.entrypoints.fastapi.routers.base import BoardRouter


class SavedTabsRouter(BoardRouter):
    """``/saved-tabs``."""

    def _register_routes(self) -> None:
        self.post("", status_code=201)(self._create)
        self.patch("/{id}")(self._update)
        self.delete("/{id}", status_code=204)(self._delete)
        self.post("/{id}/move", status_code=204)(self._move)

    async def _create(self, request: CreateSavedTabRequest) -> SavedTab:
        """Saves a tab. An id that is already saved writes nothing and answers with it."""
        return await (await self._writer()).create_saved_tab(request)

    async def _update(self, id: str, request: UpdateSavedTabRequest) -> SavedTab:
        """Replaces what a saved tab holds, unless it changed since the caller read it."""
        return await (await self._writer()).update_saved_tab(id, request)

    async def _delete(self, id: str) -> None:
        """Deletes a saved tab, if there is one."""
        await (await self._writer()).delete_saved_tab(id)

    async def _move(self, id: str, request: MoveSavedTabRequest) -> None:
        """Moves a saved tab in the list."""
        await (await self._writer()).move_saved_tab(id, request)

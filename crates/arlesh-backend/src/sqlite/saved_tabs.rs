//! [`SqliteBackend`]'s `saved_tabs` operations: the in-process core over the local file.

use arlesh_core::{
    board::WriteOrigin,
    error::WireError,
    nodes::id::RowId,
    saved_tabs::{
        self, CreateSavedTabRequest, MoveSavedTabRequest, SavedTab, UpdateSavedTabRequest,
    },
};

use super::SqliteBackend;
use crate::saved_tabs::SavedTabsPort;

/// Saved Tabs are not journaled, so each write says itself that the board changed.
#[async_trait::async_trait]
impl SavedTabsPort for SqliteBackend {
    async fn create_saved_tab(
        &self,
        request: CreateSavedTabRequest,
    ) -> Result<SavedTab, WireError> {
        let mut db = self.factory.begin().await.map_err(WireError::from_error)?;
        let saved = saved_tabs::create_saved_tab(&mut db, request, arlesh_core::clock::now())
            .await
            .map_err(WireError::from_error)?;
        db.commit().await.map_err(WireError::from_error)?;
        self.publisher.record_write(WriteOrigin::User);
        Ok(saved)
    }

    async fn update_saved_tab(
        &self,
        id: RowId,
        request: UpdateSavedTabRequest,
    ) -> Result<SavedTab, WireError> {
        let mut db = self.factory.begin().await.map_err(WireError::from_error)?;
        let saved = saved_tabs::update_saved_tab(&mut db, id, request)
            .await
            .map_err(WireError::from_error)?;
        db.commit().await.map_err(WireError::from_error)?;
        self.publisher.record_write(WriteOrigin::User);
        Ok(saved)
    }

    async fn delete_saved_tab(&self, id: RowId) -> Result<(), WireError> {
        let mut db = self.factory.begin().await.map_err(WireError::from_error)?;
        saved_tabs::delete_saved_tab(&mut db, id)
            .await
            .map_err(WireError::from_error)?;
        db.commit().await.map_err(WireError::from_error)?;
        self.publisher.record_write(WriteOrigin::User);
        Ok(())
    }

    async fn move_saved_tab(
        &self,
        id: RowId,
        request: MoveSavedTabRequest,
    ) -> Result<(), WireError> {
        let mut db = self.factory.begin().await.map_err(WireError::from_error)?;
        saved_tabs::move_saved_tab(&mut db, id, request)
            .await
            .map_err(WireError::from_error)?;
        db.commit().await.map_err(WireError::from_error)?;
        self.publisher.record_write(WriteOrigin::User);
        Ok(())
    }
}

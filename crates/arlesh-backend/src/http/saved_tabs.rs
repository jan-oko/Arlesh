//! [`HttpBackend`]'s `saved_tabs` operations: each one REST call to `arlesh-server`, as
//! `conformance/client-mode.json` lists it.

use arlesh_core::{
    error::WireError,
    nodes::id::RowId,
    saved_tabs::{CreateSavedTabRequest, MoveSavedTabRequest, SavedTab, UpdateSavedTabRequest},
};
use reqwest::Method;

use super::{segment, Call, HttpBackend};
use crate::saved_tabs::SavedTabsPort;

#[async_trait::async_trait]
impl SavedTabsPort for HttpBackend {
    async fn create_saved_tab(
        &self,
        request: CreateSavedTabRequest,
    ) -> Result<SavedTab, WireError> {
        self.write(Call::new(Method::POST, "/saved-tabs".to_owned()).json(&request))
            .await
    }

    async fn update_saved_tab(
        &self,
        id: RowId,
        request: UpdateSavedTabRequest,
    ) -> Result<SavedTab, WireError> {
        self.write(Call::new(Method::PATCH, format!("/saved-tabs/{}", segment(&id))).json(&request))
            .await
    }

    async fn delete_saved_tab(&self, id: RowId) -> Result<(), WireError> {
        self.write(Call::new(
            Method::DELETE,
            format!("/saved-tabs/{}", segment(&id)),
        ))
        .await
    }

    async fn move_saved_tab(
        &self,
        id: RowId,
        request: MoveSavedTabRequest,
    ) -> Result<(), WireError> {
        self.write(
            Call::new(Method::POST, format!("/saved-tabs/{}/move", segment(&id))).json(&request),
        )
        .await
    }
}

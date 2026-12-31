use axum::extract::{Path, State};
use chrono::SecondsFormat;
use uuid::Uuid;

use super::{Api, ApiError, JsonBody, JsonResponse};
use crate::store::{WorkspaceRecord, WorkspaceStore};
use crate::workspace::{SavedWorkspace, Workspace};

impl From<WorkspaceRecord> for SavedWorkspace {
    fn from(record: WorkspaceRecord) -> Self {
        Self {
            entry: record.workspace.entry,
            files: record.workspace.files,
            id: record.id.to_string(),
            created_at: record
                .creation_time
                .to_rfc3339_opts(SecondsFormat::AutoSi, true),
        }
    }
}

impl<S: WorkspaceStore> Api<S> {
    pub(super) async fn save_workspace(
        State(api): State<Self>,
        JsonBody(workspace): JsonBody<Workspace>,
    ) -> Result<JsonResponse<SavedWorkspace>, ApiError> {
        Ok(JsonResponse::create_ok(
            api.store_workspace(workspace).await?.into(),
        ))
    }

    pub(super) async fn store_workspace(
        &self,
        workspace: Workspace,
    ) -> Result<WorkspaceRecord, ApiError> {
        workspace.verify_files()?;

        let characters = workspace.count_characters();
        let report = self.store.save(workspace).await?;

        tracing::info!(
            id = %report.record.id,
            files = report.record.workspace.files.len(),
            characters,
            is_new = report.is_new,
            "workspace saved"
        );

        Ok(report.record)
    }

    pub(super) async fn find_workspace(
        State(api): State<Self>,
        Path(id): Path<String>,
    ) -> Result<JsonResponse<SavedWorkspace>, ApiError> {
        let id = Uuid::parse_str(&id).map_err(|_| ApiError::UnknownId)?;
        let record = api.store.find(id).await?.ok_or(ApiError::UnknownId)?;

        Ok(JsonResponse::create_ok(record.into()))
    }
}

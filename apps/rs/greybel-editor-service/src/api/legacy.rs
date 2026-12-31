use axum::extract::{Path, State};
use chrono::SecondsFormat;
use uuid::Uuid;

use super::{Api, ApiError, JsonBody, JsonResponse};
use crate::store::{WorkspaceRecord, WorkspaceStore};
use crate::workspace::{CodeRequest, CodeResponse, LegacyContent};

impl From<WorkspaceRecord> for CodeResponse {
    fn from(record: WorkspaceRecord) -> Self {
        Self {
            id: record.id.to_string(),
            content: LegacyContent::encode(&record.workspace),
            created_at: record
                .creation_time
                .to_rfc3339_opts(SecondsFormat::AutoSi, true),
        }
    }
}

impl<S: WorkspaceStore> Api<S> {
    pub(super) async fn save_code(
        State(api): State<Self>,
        JsonBody(request): JsonBody<CodeRequest>,
    ) -> Result<JsonResponse<CodeResponse>, ApiError> {
        let workspace = LegacyContent::decode(&request.content)?;

        Ok(JsonResponse::create_ok(
            api.store_workspace(workspace).await?.into(),
        ))
    }

    pub(super) async fn find_code(
        State(api): State<Self>,
        Path(id): Path<String>,
    ) -> Result<JsonResponse<CodeResponse>, ApiError> {
        let id = Uuid::parse_str(&id).map_err(|_| ApiError::UnknownId)?;
        let record = api.store.find(id).await?.ok_or(ApiError::UnknownId)?;

        Ok(JsonResponse::create_ok(record.into()))
    }
}

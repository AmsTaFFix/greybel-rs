use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use typecast_core::{Codec, Encode, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;

use super::ApiError;

pub struct JsonBody<T>(pub T);

pub struct JsonResponse<T>(pub StatusCode, pub T);

impl<T: ValidatedDecode<Json>, S: Send + Sync> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        let is_json = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("application/json"));

        if !is_json {
            return Err(ApiError::Body {
                status: StatusCode::UNSUPPORTED_MEDIA_TYPE,
                message: "Expected request with `Content-Type: application/json`".to_owned(),
            });
        }

        let bytes = Bytes::from_request(request, state)
            .await
            .map_err(|rejection| ApiError::Body {
                status: rejection.status(),
                message: rejection.body_text(),
            })?;
        let mut reader = JsonReader::new(&bytes).with_validation(true);
        let value = T::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(Self(value))
    }
}

impl<T> JsonResponse<T> {
    pub fn create_ok(value: T) -> Self {
        Self(StatusCode::OK, value)
    }
}

impl<T: Encode<Json>> IntoResponse for JsonResponse<T> {
    fn into_response(self) -> Response {
        let Self(status, value) = self;
        let body = Json::to_bytes(&value).unwrap_or_default();

        (
            status,
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            )],
            body,
        )
            .into_response()
    }
}

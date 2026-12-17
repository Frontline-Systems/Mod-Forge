use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}
impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into() }
    }
    pub fn bad(code: &'static str, m: impl Into<String>) -> Self { Self::new(StatusCode::BAD_REQUEST, code, m) }
    pub fn unauthorized(m: impl Into<String>) -> Self { Self::new(StatusCode::UNAUTHORIZED, "unauthorized", m) }
    pub fn not_found() -> Self { Self::new(StatusCode::NOT_FOUND, "not_found", "Not found") }
    pub fn conflict(code: &'static str, m: impl Into<String>) -> Self { Self::new(StatusCode::CONFLICT, code, m) }
    pub fn internal(e: impl std::fmt::Display) -> Self {
        // Details go to the log, never to the caller.
        tracing::error!("internal error: {e}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Internal error")
    }
}
impl From<rusqlite::Error> for ApiError { fn from(e: rusqlite::Error) -> Self { Self::internal(e) } }
impl From<std::io::Error> for ApiError { fn from(e: std::io::Error) -> Self { Self::internal(e) } }

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": { "code": self.code, "message": self.message } }))).into_response()
    }
}
pub type ApiResult<T> = Result<T, ApiError>;

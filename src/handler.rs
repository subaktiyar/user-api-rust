pub mod auth_handler;
pub mod user_handler;

use axum::{
    Json,
    extract::{FromRequest, Request, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::domain::error::DomainError;

pub enum AppError {
    BadRequest(String),
    Domain(DomainError),
    InternalMessage(String),
}

impl From<DomainError> for AppError {
    fn from(err: DomainError) -> Self {
        Self::Domain(err)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::BadRequest(msg) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
            }
            AppError::InternalMessage(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": msg })),
            )
                .into_response(),
            AppError::Domain(err) => match err {
                DomainError::UserNotFound => (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": err.to_string() })),
                )
                    .into_response(),
                DomainError::Duplicate => (
                    StatusCode::CONFLICT,
                    Json(json!({ "error": err.to_string() })),
                )
                    .into_response(),
                DomainError::InvalidCredentials => (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": err.to_string() })),
                )
                    .into_response(),
                DomainError::Internal(inner) => {
                    tracing::error!(error = ?inner, "internal server error");
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({ "error": "terjadi kesalahan pada server" })),
                    )
                        .into_response()
                }
            },
        }
    }
}

pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
    Json<T>: FromRequest<S, Rejection = JsonRejection>,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|_| AppError::BadRequest("format JSON tidak valid".to_string()))?;

        value
            .validate()
            .map_err(|err| AppError::BadRequest(err.to_string()))?;

        Ok(Self(value))
    }
}

pub fn parse_uuid(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw).map_err(|_| AppError::BadRequest("format UUID tidak valid".to_string()))
}

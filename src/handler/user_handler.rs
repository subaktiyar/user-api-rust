use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};

use crate::{
    domain::{
        error::DomainError,
        user::{CreateUserRequest, UpdateUserRequest},
    },
    handler::{AppError, ValidatedJson, parse_uuid},
    router::AppState,
};

pub async fn create(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<CreateUserRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user = state.user_service.create(req).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

pub async fn find_all(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let users = state.user_service.find_all().await.map_err(|err| {
        if let DomainError::Internal(inner) = err {
            tracing::error!(error = ?inner, "gagal mengambil data user");
        }
        AppError::InternalMessage("gagal mengambil data user".to_string())
    })?;
    Ok((StatusCode::OK, Json(users)))
}

pub async fn find_by_id(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_uuid(&raw_id)?;
    let user = state.user_service.find_by_id(id).await?;
    Ok((StatusCode::OK, Json(user)))
}

pub async fn update(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    ValidatedJson(req): ValidatedJson<UpdateUserRequest>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_uuid(&raw_id)?;
    let user = state.user_service.update(id, req).await?;
    Ok((StatusCode::OK, Json(user)))
}

pub async fn delete(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_uuid(&raw_id)?;
    state.user_service.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};

use crate::{
    domain::user::LoginRequest,
    handler::{AppError, ValidatedJson},
    router::AppState,
};

pub async fn login(
    State(state): State<AppState>,
    ValidatedJson(req): ValidatedJson<LoginRequest>,
) -> Result<impl IntoResponse, AppError> {
    let res = state.auth_service.login(req).await?;
    Ok((StatusCode::OK, Json(res)))
}

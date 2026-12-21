use std::sync::Arc;

use axum::{
    Json,
    extract::{Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::json;
use uuid::Uuid;

use crate::domain::user::Claims;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct AuthenticatedUserId(pub Uuid);

pub async fn jwt_auth(
    State(jwt_secret): State<Arc<String>>,
    mut req: Request,
    next: Next,
) -> Response {
    let auth_header = match req.headers().get(AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        Some(h) if !h.is_empty() => h,
        _ => return unauthorized("header Authorization wajib diisi"),
    };

    let mut parts = auth_header.splitn(2, ' ');
    let scheme = parts.next().unwrap_or("");
    let token = parts.next().unwrap_or("");

    if !scheme.eq_ignore_ascii_case("Bearer") || token.is_empty() {
        return unauthorized("format token harus: Bearer <token>");
    }

    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;

    let token_data = match jsonwebtoken::decode::<Claims>(
        token,
        &DecodingKey::from_secret(jwt_secret.as_bytes()),
        &validation,
    ) {
        Ok(data) => data,
        Err(_) => return unauthorized("token tidak valid atau sudah kedaluwarsa"),
    };

    let user_id = match Uuid::parse_str(&token_data.claims.sub) {
        Ok(id) => id,
        Err(_) => return unauthorized("subject token tidak valid"),
    };

    req.extensions_mut().insert(AuthenticatedUserId(user_id));
    next.run(req).await
}

fn unauthorized(msg: &str) -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({ "error": msg }))).into_response()
}

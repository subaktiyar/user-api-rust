use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    http::StatusCode,
    middleware,
    routing::{get, post},
};
use serde_json::json;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer, trace::TraceLayer};

use crate::{
    domain::user::{AuthService, UserService},
    handler::{auth_handler, user_handler},
    middleware::auth::jwt_auth,
};

#[derive(Clone)]
pub struct AppState {
    pub user_service: Arc<dyn UserService>,
    pub auth_service: Arc<dyn AuthService>,
}

pub fn new(
    user_service: Arc<dyn UserService>,
    auth_service: Arc<dyn AuthService>,
    jwt_secret: String,
) -> Router {
    let state = AppState {
        user_service,
        auth_service,
    };

    let auth_routes = Router::new().route("/login", post(auth_handler::login));

    let user_routes = Router::new()
        .route("/", post(user_handler::create).get(user_handler::find_all))
        .route(
            "/{id}",
            get(user_handler::find_by_id)
                .put(user_handler::update)
                .delete(user_handler::delete),
        )
        .route_layer(middleware::from_fn_with_state(
            Arc::new(jwt_secret),
            jwt_auth,
        ));

    Router::new()
        .route("/health", get(health))
        .nest("/api/v1/auth", auth_routes)
        .nest("/api/v1/users", user_routes)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(10),
        ))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health() -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

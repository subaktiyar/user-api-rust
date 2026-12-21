use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use user_api_rust::{
    domain::{
        error::DomainError,
        user::{User, UserRepository},
    },
    router,
    service::{auth_service::AuthServiceImpl, user_service::UserServiceImpl},
};

const TEST_JWT_SECRET: &str = "test-super-secret-key";

#[derive(Default)]
struct InMemoryUserRepository {
    users: Mutex<Vec<User>>,
}

impl InMemoryUserRepository {
    fn with_seed_user(username: &str, email: &str, plain_password: &str) -> Self {
        let now = Utc::now();
        let password_hash = bcrypt::hash(plain_password, 4).expect("hash seed password");
        let user = User {
            id: Uuid::now_v7(),
            username: username.to_string(),
            email: email.to_string(),
            password_hash,
            created_at: now,
            updated_at: now,
        };
        Self {
            users: Mutex::new(vec![user]),
        }
    }
}

#[async_trait]
impl UserRepository for InMemoryUserRepository {
    async fn create(&self, user: &mut User) -> Result<(), DomainError> {
        let mut users = self.users.lock().unwrap();
        if users
            .iter()
            .any(|u| u.username == user.username || u.email == user.email)
        {
            return Err(DomainError::Duplicate);
        }
        let now = Utc::now();
        user.created_at = now;
        user.updated_at = now;
        users.push(user.clone());
        Ok(())
    }

    async fn find_all(&self) -> Result<Vec<User>, DomainError> {
        let mut users = self.users.lock().unwrap().clone();
        users.sort_by_key(|a| std::cmp::Reverse(a.id));
        Ok(users)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<User, DomainError> {
        let users = self.users.lock().unwrap();
        users
            .iter()
            .find(|u| u.id == id)
            .cloned()
            .ok_or(DomainError::UserNotFound)
    }

    async fn find_by_email(&self, email: &str) -> Result<User, DomainError> {
        let users = self.users.lock().unwrap();
        users
            .iter()
            .find(|u| u.email == email)
            .cloned()
            .ok_or(DomainError::UserNotFound)
    }

    async fn update(&self, user: &mut User) -> Result<(), DomainError> {
        let mut users = self.users.lock().unwrap();
        if users
            .iter()
            .any(|u| u.id != user.id && (u.username == user.username || u.email == user.email))
        {
            return Err(DomainError::Duplicate);
        }
        let target = users
            .iter_mut()
            .find(|u| u.id == user.id)
            .ok_or(DomainError::UserNotFound)?;
        user.updated_at = Utc::now();
        *target = user.clone();
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let mut users = self.users.lock().unwrap();
        let before = users.len();
        users.retain(|u| u.id != id);
        if users.len() == before {
            return Err(DomainError::UserNotFound);
        }
        Ok(())
    }
}

fn build_test_app(repo: Arc<dyn UserRepository>) -> Router {
    let user_service = Arc::new(UserServiceImpl::new(repo.clone()));
    let auth_service = Arc::new(AuthServiceImpl::new(repo, TEST_JWT_SECRET.to_string()));
    router::new(user_service, auth_service, TEST_JWT_SECRET.to_string())
}

async fn read_json(body: Body) -> Value {
    let bytes = body.collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn login_and_get_token(app: &Router, email: &str, password: &str) -> String {
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "email": email, "password": password }).to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = read_json(res.into_body()).await;
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["expires_in"], 86400);
    body["access_token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn health_check_returns_ok() {
    let repo = Arc::new(InMemoryUserRepository::default());
    let app = build_test_app(repo);

    let res = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let body = read_json(res.into_body()).await;
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn protected_route_requires_valid_jwt() {
    let repo = Arc::new(InMemoryUserRepository::default());
    let app = build_test_app(repo);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/users")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let res_bad_token = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/users")
                .header(header::AUTHORIZATION, "Bearer invalid.jwt.token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_bad_token.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_rejects_invalid_credentials() {
    let repo = Arc::new(InMemoryUserRepository::with_seed_user(
        "admin",
        "admin@example.com",
        "secret123",
    ));
    let app = build_test_app(repo);

    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "email": "admin@example.com", "password": "wrongpassword" }).to_string(),
        ))
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let body = read_json(res.into_body()).await;
    assert_eq!(body["error"], "email atau password salah");
}

#[tokio::test]
async fn full_user_crud_flow_with_jwt() {
    let repo = Arc::new(InMemoryUserRepository::with_seed_user(
        "admin",
        "admin@example.com",
        "secret123",
    ));
    let app = build_test_app(repo);

    let token = login_and_get_token(&app, "admin@example.com", "secret123").await;
    let auth_header = format!("Bearer {token}");

    // 1. Create user
    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::AUTHORIZATION, &auth_header)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "budi",
                        "email": "budi@example.com",
                        "password": "password123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created = read_json(create_res.into_body()).await;
    assert_eq!(created["username"], "budi");
    assert_eq!(created["email"], "budi@example.com");
    assert!(created.get("password_hash").is_none());
    let created_id = created["id"].as_str().unwrap().to_string();

    // 2. Duplicate email -> 409 Conflict
    let dup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::AUTHORIZATION, &auth_header)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "budi2",
                        "email": "budi@example.com",
                        "password": "password123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    // 3. Find all
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/users")
                .header(header::AUTHORIZATION, &auth_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list = read_json(list_res.into_body()).await;
    assert_eq!(list.as_array().unwrap().len(), 2);

    // 4. Find by ID
    let get_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/users/{created_id}"))
                .header(header::AUTHORIZATION, &auth_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);

    // 5. Update user (partial update)
    let update_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/v1/users/{created_id}"))
                .header(header::AUTHORIZATION, &auth_header)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "username": "budi_updated" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_res.status(), StatusCode::OK);
    let updated = read_json(update_res.into_body()).await;
    assert_eq!(updated["username"], "budi_updated");
    assert_eq!(updated["email"], "budi@example.com");

    // 6. Delete user
    let delete_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/users/{created_id}"))
                .header(header::AUTHORIZATION, &auth_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(delete_res.status(), StatusCode::NO_CONTENT);

    // 7. Find deleted user -> 404 Not Found
    let not_found_res = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/users/{created_id}"))
                .header(header::AUTHORIZATION, &auth_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_found_res.status(), StatusCode::NOT_FOUND);
}

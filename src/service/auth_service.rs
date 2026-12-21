use std::sync::Arc;

use anyhow::Context;
use async_trait::async_trait;
use chrono::Utc;
use jsonwebtoken::{Algorithm, EncodingKey, Header};

use crate::domain::{
    error::DomainError,
    user::{AuthService, Claims, LoginRequest, LoginResponse, UserRepository},
};

const JWT_TTL_SECONDS: i64 = 24 * 60 * 60;

pub struct AuthServiceImpl {
    repo: Arc<dyn UserRepository>,
    jwt_secret: Vec<u8>,
    ttl_seconds: i64,
}

impl AuthServiceImpl {
    pub fn new(repo: Arc<dyn UserRepository>, jwt_secret: String) -> Self {
        Self {
            repo,
            jwt_secret: jwt_secret.into_bytes(),
            ttl_seconds: JWT_TTL_SECONDS,
        }
    }
}

#[async_trait]
impl AuthService for AuthServiceImpl {
    async fn login(&self, req: LoginRequest) -> Result<LoginResponse, DomainError> {
        let user = match self.repo.find_by_email(&req.email).await {
            Ok(user) => user,
            Err(DomainError::UserNotFound) => return Err(DomainError::InvalidCredentials),
            Err(err) => return Err(err),
        };

        let password = req.password;
        let hash = user.password_hash.clone();

        let is_valid = tokio::task::spawn_blocking(move || bcrypt::verify(&password, &hash))
            .await
            .context("join bcrypt verify task")?
            .unwrap_or(false);

        if !is_valid {
            return Err(DomainError::InvalidCredentials);
        }

        let now = Utc::now().timestamp();
        let claims = Claims {
            sub: user.id.to_string(),
            iat: now as usize,
            exp: (now + self.ttl_seconds) as usize,
        };

        let signed = jsonwebtoken::encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(&self.jwt_secret),
        )
        .context("sign jwt")?;

        Ok(LoginResponse {
            access_token: signed,
            token_type: "Bearer".to_string(),
            expires_in: self.ttl_seconds,
        })
    }
}

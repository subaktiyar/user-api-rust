use std::sync::Arc;

use anyhow::Context;
use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    error::DomainError,
    user::{CreateUserRequest, UpdateUserRequest, User, UserRepository, UserService},
};

pub struct UserServiceImpl {
    repo: Arc<dyn UserRepository>,
}

impl UserServiceImpl {
    pub fn new(repo: Arc<dyn UserRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl UserService for UserServiceImpl {
    async fn create(&self, req: CreateUserRequest) -> Result<User, DomainError> {
        let id = Uuid::now_v7();
        let password = req.password;

        let password_hash = tokio::task::spawn_blocking(move || {
            bcrypt::hash(&password, bcrypt::DEFAULT_COST)
        })
        .await
        .context("join bcrypt hash task")?
        .context("hash password")?;

        let now = Utc::now();
        let mut user = User {
            id,
            username: req.username,
            email: req.email,
            password_hash,
            created_at: now,
            updated_at: now,
        };

        self.repo.create(&mut user).await?;
        Ok(user)
    }

    async fn find_all(&self) -> Result<Vec<User>, DomainError> {
        self.repo.find_all().await
    }

    async fn find_by_id(&self, id: Uuid) -> Result<User, DomainError> {
        self.repo.find_by_id(id).await
    }

    async fn update(&self, id: Uuid, req: UpdateUserRequest) -> Result<User, DomainError> {
        let mut existing = self.repo.find_by_id(id).await?;

        if let Some(username) = req.username {
            existing.username = username;
        }
        if let Some(email) = req.email {
            existing.email = email;
        }
        if let Some(password) = req.password {
            let password_hash = tokio::task::spawn_blocking(move || {
                bcrypt::hash(&password, bcrypt::DEFAULT_COST)
            })
            .await
            .context("join bcrypt hash task")?
            .context("hash password")?;

            existing.password_hash = password_hash;
        }

        self.repo.update(&mut existing).await?;
        Ok(existing)
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        self.repo.delete(id).await
    }
}

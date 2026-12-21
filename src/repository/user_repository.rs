use anyhow::Context;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    error::DomainError,
    user::{User, UserRepository},
};

pub struct PgUserRepository {
    db: PgPool,
}

impl PgUserRepository {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn create(&self, user: &mut User) -> Result<(), DomainError> {
        let query = r#"
            INSERT INTO users (id, username, email, password_hash)
            VALUES ($1, $2, $3, $4)
            RETURNING created_at, updated_at
        "#;

        let res: Result<(DateTime<Utc>, DateTime<Utc>), sqlx::Error> = sqlx::query_as(query)
            .bind(user.id)
            .bind(&user.username)
            .bind(&user.email)
            .bind(&user.password_hash)
            .fetch_one(&self.db)
            .await;

        match res {
            Ok((created_at, updated_at)) => {
                user.created_at = created_at;
                user.updated_at = updated_at;
                Ok(())
            }
            Err(err) => {
                if is_unique_violation(&err) {
                    return Err(DomainError::Duplicate);
                }
                Err(anyhow::Error::from(err).context("insert user").into())
            }
        }
    }

    async fn find_all(&self) -> Result<Vec<User>, DomainError> {
        let query = r#"
            SELECT id, username, email, password_hash, created_at, updated_at
            FROM users
            ORDER BY id DESC
        "#;

        let users = sqlx::query_as::<_, User>(query)
            .fetch_all(&self.db)
            .await
            .context("query users")?;

        Ok(users)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<User, DomainError> {
        let query = r#"
            SELECT id, username, email, password_hash, created_at, updated_at
            FROM users
            WHERE id = $1
        "#;

        let user = sqlx::query_as::<_, User>(query)
            .bind(id)
            .fetch_optional(&self.db)
            .await
            .context("find user by id")?;

        user.ok_or(DomainError::UserNotFound)
    }

    async fn find_by_email(&self, email: &str) -> Result<User, DomainError> {
        let query = r#"
            SELECT id, username, email, password_hash, created_at, updated_at
            FROM users
            WHERE email = $1
        "#;

        let user = sqlx::query_as::<_, User>(query)
            .bind(email)
            .fetch_optional(&self.db)
            .await
            .context("find user by email")?;

        user.ok_or(DomainError::UserNotFound)
    }

    async fn update(&self, user: &mut User) -> Result<(), DomainError> {
        let query = r#"
            UPDATE users
            SET username = $1, email = $2, password_hash = $3, updated_at = NOW()
            WHERE id = $4
            RETURNING updated_at
        "#;

        let res: Result<Option<(DateTime<Utc>,)>, sqlx::Error> = sqlx::query_as(query)
            .bind(&user.username)
            .bind(&user.email)
            .bind(&user.password_hash)
            .bind(user.id)
            .fetch_optional(&self.db)
            .await;

        match res {
            Ok(Some((updated_at,))) => {
                user.updated_at = updated_at;
                Ok(())
            }
            Ok(None) => Err(DomainError::UserNotFound),
            Err(err) => {
                if is_unique_violation(&err) {
                    return Err(DomainError::Duplicate);
                }
                Err(anyhow::Error::from(err).context("update user").into())
            }
        }
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let query = "DELETE FROM users WHERE id = $1";
        let result = sqlx::query(query)
            .bind(id)
            .execute(&self.db)
            .await
            .context("delete user")?;

        if result.rows_affected() == 0 {
            return Err(DomainError::UserNotFound);
        }

        Ok(())
    }
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505")
    )
}

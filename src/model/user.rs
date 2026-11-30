use crate::model::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model::ModelController;
use crate::util::password::hash_password;

/// Row of the `users` table (see migrations/000001_init_schema.up.sql).
/// It should omit password
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Row of the `users` table including the password hash.
/// Internal use only (e.g. login verification) — not Serialize, so it can't leak into a response.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct UserWithPassword {
    pub id: Uuid,
    pub username: String,
    pub password: String,
}

/// Payload for creating a user; `id` and timestamps are set by the DB defaults.
#[derive(Debug, Deserialize)]
pub struct UserForCreate {
    pub username: String,
    pub password: String,
}

impl ModelController {
    pub async fn create_user(&self, uc: &UserForCreate) -> Result<User> {
        let password_hash = hash_password(&uc.password)
            .map_err(|e| Error::UserPasswordHashFail { msg: e.to_string() })?;

        let user = sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (username, password)
            VALUES ($1, $2)
            RETURNING id, username, created_at, updated_at
            "#,
        )
        .bind(&uc.username)
        .bind(&password_hash)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| match e.as_database_error() {
            // Postgres 23505: `username` UNIQUE constraint.
            Some(db_err) if db_err.is_unique_violation() => Error::UserAlreadyExists {
                username: uc.username.clone(),
            },
            _ => Error::UserCreateFail { msg: e.to_string() },
        })?;

        Ok(user)
    }

    pub async fn list_users(&self) -> Result<Vec<User>> {
        let users = sqlx::query_as::<_, User>(
            r#"
            SELECT id, username, created_at, updated_at
            FROM users
            ORDER BY created_at
            "#,
        )
        .fetch_all(&self.pg_pool)
        .await
        .map_err(|e| Error::UserListFail { msg: e.to_string() })?;

        Ok(users)
    }

    pub async fn get_user_by_id(&self, id: Uuid) -> Result<User> {
        let user = sqlx::query_as::<_, User>(
            r#"
            SELECT id, username, created_at, updated_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::RowNotFound => Error::NotFound { id: id.to_string() },
            e => Error::UserGetByIdFail {
                id: id.to_string(),
                msg: e.to_string(),
            },
        })?;

        Ok(user)
    }

    pub async fn get_user_by_username(&self, username: &str) -> Result<UserWithPassword> {
        let user = sqlx::query_as::<_, UserWithPassword>(
            r#"
            SELECT id, username, password
            FROM users
            WHERE username = $1
            "#,
        )
        .bind(username)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| Error::UserGetByUsernameFail {
            username: username.to_string(),
            msg: e.to_string(),
        })?;

        Ok(user)
    }

    pub async fn delete_user(&self, id: Uuid) -> Result<User> {
        let user = sqlx::query_as::<_, User>(
            r#"
            DELETE FROM users
            WHERE id = $1
            RETURNING id, username, created_at, updated_at
            "#,
        )
        .bind(id)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::RowNotFound => Error::NotFound { id: id.to_string() },
            e => Error::UserDeleteFail {
                id: id.to_string(),
                msg: e.to_string(),
            },
        })?;

        Ok(user)
    }
}

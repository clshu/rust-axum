use crate::model::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::util::password::hash_password;

/// Row of the `users` table (see migrations/000001_init_schema.up.sql).
/// It should omit password
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct UserRecord {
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

/// CRUD operations on the `users` table. Owned by `ModelManager`.
#[derive(Clone)]
pub struct User {
    pg_pool: PgPool,
}

impl User {
    pub fn new(pg_pool: PgPool) -> Self {
        Self { pg_pool }
    }

    pub async fn create(&self, uc: &UserForCreate) -> Result<UserRecord> {
        let password_hash = hash_password(&uc.password)
            .map_err(|e| Error::UserPasswordHashFail { msg: e.to_string() })?;

        let user = sqlx::query_as::<_, UserRecord>(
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

    pub async fn list(&self) -> Result<Vec<UserRecord>> {
        let users = sqlx::query_as::<_, UserRecord>(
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

    pub async fn get_by_id(&self, id: Uuid) -> Result<UserRecord> {
        let user = sqlx::query_as::<_, UserRecord>(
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

    pub async fn get_by_username(&self, username: &str) -> Result<UserWithPassword> {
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

    pub async fn delete(&self, id: Uuid) -> Result<UserRecord> {
        let user = sqlx::query_as::<_, UserRecord>(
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

// region:    --- Tests

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use uuid::Uuid;

    use super::*;
    use crate::model::test_support::{delete_all, new_mm, test_then_cleanup, unique_name};
    use crate::util::password::compare_password;

    fn user_for_create(prefix: &str, password: &str) -> Result<UserForCreate> {
        Ok(UserForCreate {
            username: unique_name(prefix)?,
            password: password.to_string(),
        })
    }

    async fn delete_users(users: &User, ids: &[Uuid]) -> Result<()> {
        delete_all(ids, async |id| users.delete(id).await.map(|_| ())).await
    }

    #[tokio::test]
    async fn test_create_and_get() -> Result<()> {
        let mm = new_mm().await?;
        let uc = user_for_create("model_user_create", "welcome_create")?;
        let user = mm.user.create(&uc).await?;

        let test_result = async {
            ensure!(user.username == uc.username, "created wrong username");

            // -- get_by_id returns the same row.
            let got = mm.user.get_by_id(user.id).await?;
            ensure!(got.id == user.id, "get_by_id returned another id");
            ensure!(
                got.username == uc.username,
                "get_by_id returned another username"
            );
            ensure!(got.created_at == user.created_at, "created_at changed");

            // -- get_by_username returns the password hash, not the password.
            let with_pwd = mm.user.get_by_username(&uc.username).await?;
            ensure!(
                with_pwd.id == user.id,
                "get_by_username returned another id"
            );
            ensure!(
                with_pwd.password != uc.password,
                "password stored in plain text"
            );
            ensure!(
                compare_password(&uc.password, &with_pwd.password),
                "stored hash does not match the password"
            );
            ensure!(
                !compare_password("wrong_password", &with_pwd.password),
                "stored hash matches a wrong password"
            );

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_users(&mm.user, &[user.id]).await)
    }

    #[tokio::test]
    async fn test_create_duplicate_fails() -> Result<()> {
        let mm = new_mm().await?;
        let uc = user_for_create("model_user_dup", "welcome_dup")?;
        let user = mm.user.create(&uc).await?;

        let test_result = async {
            let dup = UserForCreate {
                username: uc.username.clone(),
                password: "another_password".to_string(),
            };
            let res = mm.user.create(&dup).await;
            ensure!(
                matches!(&res, Err(Error::UserAlreadyExists { username }) if *username == uc.username),
                "expected UserAlreadyExists, got {res:?}"
            );
            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_users(&mm.user, &[user.id]).await)
    }

    #[tokio::test]
    async fn test_list() -> Result<()> {
        let mm = new_mm().await?;
        let mut ids = Vec::new();
        let mut names = Vec::new();

        let test_result = async {
            for prefix in [
                "model_user_list_a",
                "model_user_list_b",
                "model_user_list_c",
            ] {
                let uc = user_for_create(prefix, "welcome_list")?;
                let user = mm.user.create(&uc).await?;
                ids.push(user.id);
                names.push(uc.username);
            }

            // Other tests (and the dev server) add users too: only look at ours.
            let listed: Vec<String> = mm
                .user
                .list()
                .await?
                .into_iter()
                .filter(|u| ids.contains(&u.id))
                .map(|u| u.username)
                .collect();
            ensure!(
                listed == names,
                "expected {names:?} in order, got {listed:?}"
            );

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_users(&mm.user, &ids).await)
    }

    #[tokio::test]
    async fn test_delete() -> Result<()> {
        let mm = new_mm().await?;
        let uc = user_for_create("model_user_delete", "welcome_delete")?;
        let user = mm.user.create(&uc).await?;

        let test_result = async {
            let deleted = mm.user.delete(user.id).await?;
            ensure!(deleted.id == user.id, "delete returned another id");

            let res = mm.user.get_by_id(user.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "deleted user still found: {res:?}"
            );

            let res = mm.user.delete(user.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "second delete should be NotFound: {res:?}"
            );

            Ok(())
        }
        .await;

        // Already deleted when the test passes; this cleans up after a failure.
        test_then_cleanup(test_result, delete_users(&mm.user, &[user.id]).await)
    }

    #[tokio::test]
    async fn test_unknown_errors() -> Result<()> {
        let mm = new_mm().await?;
        let id = Uuid::new_v4();
        let id_str = id.to_string();

        let res = mm.user.get_by_id(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "get_by_id: expected NotFound, got {res:?}"
        );

        let res = mm.user.delete(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "delete: expected NotFound, got {res:?}"
        );

        let username = unique_name("model_user_unknown")?;
        let res = mm.user.get_by_username(&username).await;
        ensure!(
            matches!(&res, Err(Error::UserGetByUsernameFail { username: u, .. }) if *u == username),
            "get_by_username: expected UserGetByUsernameFail, got {res:?}"
        );

        Ok(())
    }
}

// endregion: --- Tests

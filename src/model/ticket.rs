use crate::model::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

/// Row of the `tickets` table (see migrations/000002_tickets_schema.up.sql).
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct TicketRecord {
    pub id: Uuid,
    pub title: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Payload for creating a ticket; `id` and timestamps are set by the DB defaults.
#[derive(Debug, Deserialize)]
pub struct TicketForCreate {
    pub title: String,
}

/// CRUD operations on the `tickets` table. Owned by `ModelManager`.
#[derive(Clone)]
pub struct Ticket {
    pg_pool: PgPool,
}

impl Ticket {
    pub fn new(pg_pool: PgPool) -> Self {
        Self { pg_pool }
    }

    pub async fn create(&self, tc: &TicketForCreate) -> Result<TicketRecord> {
        let ticket = sqlx::query_as::<_, TicketRecord>(
            r#"
            INSERT INTO tickets (title)
            VALUES ($1)
            RETURNING id, title, created_at, updated_at
            "#,
        )
        .bind(&tc.title)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| Error::TicketCreateFail { msg: e.to_string() })?;

        Ok(ticket)
    }

    pub async fn get_by_id(&self, id: Uuid) -> Result<TicketRecord> {
        let ticket = sqlx::query_as::<_, TicketRecord>(
            r#"
            SELECT id, title, created_at, updated_at
            FROM tickets
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::RowNotFound => Error::NotFound { id: id.to_string() },
            e => Error::TicketGetByIdFail {
                id: id.to_string(),
                msg: e.to_string(),
            },
        })?;

        Ok(ticket)
    }

    pub async fn list(&self) -> Result<Vec<TicketRecord>> {
        let tickets = sqlx::query_as::<_, TicketRecord>(
            r#"
            SELECT id, title, created_at, updated_at
            FROM tickets
            ORDER BY created_at
            "#,
        )
        .fetch_all(&self.pg_pool)
        .await
        .map_err(|e| Error::TicketListFail { msg: e.to_string() })?;

        Ok(tickets)
    }

    pub async fn delete(&self, id: Uuid) -> Result<TicketRecord> {
        let ticket = sqlx::query_as::<_, TicketRecord>(
            r#"
            DELETE FROM tickets
            WHERE id = $1
            RETURNING id, title, created_at, updated_at
            "#,
        )
        .bind(id)
        .fetch_one(&self.pg_pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::RowNotFound => Error::NotFound { id: id.to_string() },
            e => Error::TicketDeleteFail {
                id: id.to_string(),
                msg: e.to_string(),
            },
        })?;

        Ok(ticket)
    }
}

// region:    --- Tests

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use uuid::Uuid;

    use super::*;
    use crate::model::test_support::{delete_all, new_mm, test_then_cleanup, unique_name};

    fn ticket_for_create(prefix: &str) -> Result<TicketForCreate> {
        Ok(TicketForCreate {
            title: unique_name(prefix)?,
        })
    }

    async fn delete_tickets(tickets: &Ticket, ids: &[Uuid]) -> Result<()> {
        delete_all(ids, async |id| tickets.delete(id).await.map(|_| ())).await
    }

    #[tokio::test]
    async fn test_create_and_get_by_id() -> Result<()> {
        let mm = new_mm().await?;
        let tc = ticket_for_create("model_ticket_create")?;
        let ticket = mm.ticket.create(&tc).await?;

        let test_result = async {
            ensure!(ticket.title == tc.title, "created wrong title");
            ensure!(
                ticket.created_at == ticket.updated_at,
                "a new ticket should have created_at == updated_at"
            );

            let got = mm.ticket.get_by_id(ticket.id).await?;
            ensure!(got.id == ticket.id, "get_by_id returned another id");
            ensure!(got.title == tc.title, "get_by_id returned another title");
            ensure!(got.created_at == ticket.created_at, "created_at changed");

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_tickets(&mm.ticket, &[ticket.id]).await)
    }

    #[tokio::test]
    async fn test_list() -> Result<()> {
        let mm = new_mm().await?;
        let mut ids = Vec::new();
        let mut titles = Vec::new();

        let test_result = async {
            for prefix in [
                "model_ticket_list_a",
                "model_ticket_list_b",
                "model_ticket_list_c",
            ] {
                let tc = ticket_for_create(prefix)?;
                let ticket = mm.ticket.create(&tc).await?;
                ids.push(ticket.id);
                titles.push(tc.title);
            }

            // Other tests (and the dev server) add tickets too: only look at ours.
            let listed: Vec<String> = mm
                .ticket
                .list()
                .await?
                .into_iter()
                .filter(|t| ids.contains(&t.id))
                .map(|t| t.title)
                .collect();
            ensure!(
                listed == titles,
                "expected {titles:?} in order, got {listed:?}"
            );

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_tickets(&mm.ticket, &ids).await)
    }

    #[tokio::test]
    async fn test_delete() -> Result<()> {
        let mm = new_mm().await?;
        let tc = ticket_for_create("model_ticket_delete")?;
        let ticket = mm.ticket.create(&tc).await?;

        let test_result = async {
            let deleted = mm.ticket.delete(ticket.id).await?;
            ensure!(deleted.id == ticket.id, "delete returned another id");
            ensure!(deleted.title == tc.title, "delete returned another title");

            let res = mm.ticket.get_by_id(ticket.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "deleted ticket still found: {res:?}"
            );

            let res = mm.ticket.delete(ticket.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "second delete should be NotFound: {res:?}"
            );

            Ok(())
        }
        .await;

        // Already deleted when the test passes; this cleans up after a failure.
        test_then_cleanup(test_result, delete_tickets(&mm.ticket, &[ticket.id]).await)
    }

    #[tokio::test]
    async fn test_unknown_id_errors() -> Result<()> {
        let mm = new_mm().await?;
        let id = Uuid::new_v4();
        let id_str = id.to_string();

        let res = mm.ticket.get_by_id(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "get_by_id: expected NotFound, got {res:?}"
        );

        let res = mm.ticket.delete(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "delete: expected NotFound, got {res:?}"
        );

        Ok(())
    }
}

// endregion: --- Tests

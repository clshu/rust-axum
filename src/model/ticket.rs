use crate::model::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model::ModelController;

/// Row of the `tickets` table (see migrations/000002_tickets_schema.up.sql).
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Ticket {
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

impl ModelController {
    pub async fn create_ticket(&self, tc: &TicketForCreate) -> Result<Ticket> {
        let ticket = sqlx::query_as::<_, Ticket>(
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

    pub async fn get_ticket_by_id(&self, id: Uuid) -> Result<Ticket> {
        let ticket = sqlx::query_as::<_, Ticket>(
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

    pub async fn list_tickets(&self) -> Result<Vec<Ticket>> {
        let tickets = sqlx::query_as::<_, Ticket>(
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

    pub async fn delete_ticket(&self, id: Uuid) -> Result<Ticket> {
        let ticket = sqlx::query_as::<_, Ticket>(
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
    use crate::model::test_support::{delete_all, new_mc, test_then_cleanup, unique_name};

    fn ticket_for_create(prefix: &str) -> Result<TicketForCreate> {
        Ok(TicketForCreate {
            title: unique_name(prefix)?,
        })
    }

    async fn delete_tickets(mc: &ModelController, ids: &[Uuid]) -> Result<()> {
        delete_all(ids, async |id| mc.delete_ticket(id).await.map(|_| ())).await
    }

    #[tokio::test]
    async fn test_create_and_get_ticket() -> Result<()> {
        let mc = new_mc().await?;
        let tc = ticket_for_create("model_ticket_create")?;
        let ticket = mc.create_ticket(&tc).await?;

        let test_result = async {
            ensure!(ticket.title == tc.title, "created wrong title");
            ensure!(
                ticket.created_at == ticket.updated_at,
                "a new ticket should have created_at == updated_at"
            );

            let got = mc.get_ticket_by_id(ticket.id).await?;
            ensure!(got.id == ticket.id, "get_ticket_by_id returned another id");
            ensure!(got.title == tc.title, "get_ticket_by_id returned another title");
            ensure!(got.created_at == ticket.created_at, "created_at changed");

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_tickets(&mc, &[ticket.id]).await)
    }

    #[tokio::test]
    async fn test_list_tickets() -> Result<()> {
        let mc = new_mc().await?;
        let mut ids = Vec::new();
        let mut titles = Vec::new();

        let test_result = async {
            for prefix in ["model_ticket_list_a", "model_ticket_list_b", "model_ticket_list_c"] {
                let tc = ticket_for_create(prefix)?;
                let ticket = mc.create_ticket(&tc).await?;
                ids.push(ticket.id);
                titles.push(tc.title);
            }

            // Other tests (and the dev server) add tickets too: only look at ours.
            let listed: Vec<String> = mc
                .list_tickets()
                .await?
                .into_iter()
                .filter(|t| ids.contains(&t.id))
                .map(|t| t.title)
                .collect();
            ensure!(listed == titles, "expected {titles:?} in order, got {listed:?}");

            Ok(())
        }
        .await;

        test_then_cleanup(test_result, delete_tickets(&mc, &ids).await)
    }

    #[tokio::test]
    async fn test_delete_ticket() -> Result<()> {
        let mc = new_mc().await?;
        let tc = ticket_for_create("model_ticket_delete")?;
        let ticket = mc.create_ticket(&tc).await?;

        let test_result = async {
            let deleted = mc.delete_ticket(ticket.id).await?;
            ensure!(deleted.id == ticket.id, "delete_ticket returned another id");
            ensure!(deleted.title == tc.title, "delete_ticket returned another title");

            let res = mc.get_ticket_by_id(ticket.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "deleted ticket still found: {res:?}"
            );

            let res = mc.delete_ticket(ticket.id).await;
            ensure!(
                matches!(res, Err(Error::NotFound { .. })),
                "second delete should be NotFound: {res:?}"
            );

            Ok(())
        }
        .await;

        // Already deleted when the test passes; this cleans up after a failure.
        test_then_cleanup(test_result, delete_tickets(&mc, &[ticket.id]).await)
    }

    #[tokio::test]
    async fn test_unknown_ticket_errors() -> Result<()> {
        let mc = new_mc().await?;
        let id = Uuid::new_v4();
        let id_str = id.to_string();

        let res = mc.get_ticket_by_id(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "get_ticket_by_id: expected NotFound, got {res:?}"
        );

        let res = mc.delete_ticket(id).await;
        ensure!(
            matches!(&res, Err(Error::NotFound { id }) if *id == id_str),
            "delete_ticket: expected NotFound, got {res:?}"
        );

        Ok(())
    }
}

// endregion: --- Tests

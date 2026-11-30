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

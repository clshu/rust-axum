use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::model::ModelController;

/// Row of the `tickets` table (see migrations/000002_tickets_schema.up.sql).
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Ticket {
    pub id: Uuid,
    pub title: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Payload for creating a ticket; `id` and timestamps are set by the DB defaults.
#[derive(Debug, Deserialize)]
pub struct TicketForCreate {
    pub title: Option<String>,
}

impl ModelController {
    pub async fn create_ticket(&self, tc: &TicketForCreate) -> anyhow::Result<Ticket> {
        let ticket = sqlx::query_as::<_, Ticket>(
            r#"
            INSERT INTO tickets (title)
            VALUES ($1)
            RETURNING id, title, created_at, updated_at
            "#,
        )
        .bind(&tc.title)
        .fetch_one(&self.pg_pool)
        .await?;

        Ok(ticket)
    }
}

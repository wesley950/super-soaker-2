use chrono::{DateTime, Utc};
use diesel::{Insertable, Queryable, Selectable, pg::Pg};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::schema::{clusters, configurations, responses};

#[derive(Debug, Queryable, Selectable, Insertable, Deserialize)]
#[diesel(table_name = configurations)]
#[diesel(check_for_backend(Pg))]
pub struct Configuration {
    pub id: Uuid,
    pub label: String,
    pub seeder_prompt: String,
    pub writer_prompt: String,
    pub strategy_refiner_prompt: Option<String>,
    pub outliner_prompt: Option<String>,
    pub humanizer_prompt: Option<String>,
    pub repetitions: i32,
}

#[derive(Debug, Queryable, Selectable, Insertable, Deserialize, Serialize)]
#[diesel(table_name = clusters)]
#[diesel(check_for_backend(Pg))]
pub struct Cluster {
    pub id: Uuid,
    pub configuration_id: Uuid,
    pub content: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Queryable, Selectable, Insertable, Deserialize, Serialize)]
#[diesel(table_name = responses)]
#[diesel(check_for_backend(Pg))]
pub struct Response {
    pub id: Uuid,
    pub cluster_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

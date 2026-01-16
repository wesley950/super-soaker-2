use crate::{
    models::{Cluster, Configuration, Response},
    schema::{clusters, configurations, responses},
};
use diesel::{PgConnection, RunQueryDsl};
use eyre::Result;

pub async fn ingest_settings(conn: &mut PgConnection) -> Result<()> {
    let configs_json = std::fs::read_to_string("configs.json")?;
    let configs = serde_json::from_str::<Vec<Configuration>>(&configs_json)?;

    for config in configs {
        diesel::insert_into(configurations::table)
            .values(&config)
            .execute(conn)?;
    }

    let clusters_json = std::fs::read_to_string("clusters.json")?;
    let clusters = serde_json::from_str::<Vec<Cluster>>(&clusters_json)?;

    for cluster in clusters {
        diesel::insert_into(clusters::table)
            .values(&cluster)
            .execute(conn)?;
    }

    let responses_json = std::fs::read_to_string("responses.json")?;
    let responses = serde_json::from_str::<Vec<Response>>(&responses_json)?;

    for response in responses {
        diesel::insert_into(responses::table)
            .values(&response)
            .execute(conn)?;
    }

    Ok(())
}

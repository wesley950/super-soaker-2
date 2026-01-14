use std::env;

use article_generator::{
    models::{Cluster, Configuration, Response},
    schema::{clusters, configurations, responses},
};
use diesel::{Connection, PgConnection, RunQueryDsl};
use dotenvy::dotenv;
use env_logger::Env;
use eyre::Result;

fn main() -> Result<()> {
    dotenv().ok();
    env_logger::init_from_env(Env::default().default_filter_or("info"));

    let database_url = env::var("DATABASE_URL")?;
    let mut conn = PgConnection::establish(&database_url)?;

    let configs_json = std::fs::read_to_string("configs.json")?;
    let configs = serde_json::from_str::<Vec<Configuration>>(&configs_json)?;

    for config in configs {
        diesel::insert_into(configurations::table)
            .values(&config)
            .execute(&mut conn)?;
    }

    let clusters_json = std::fs::read_to_string("clusters.json")?;
    let clusters = serde_json::from_str::<Vec<Cluster>>(&clusters_json)?;

    for cluster in clusters {
        diesel::insert_into(clusters::table)
            .values(&cluster)
            .execute(&mut conn)?;
    }

    let responses_json = std::fs::read_to_string("responses.json")?;
    let responses = serde_json::from_str::<Vec<Response>>(&responses_json)?;

    for response in responses {
        diesel::insert_into(responses::table)
            .values(&response)
            .execute(&mut conn)?;
    }

    Ok(())
}

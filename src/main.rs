use std::env;

use clap::Parser;
use diesel::{Connection, PgConnection};
use dotenvy::dotenv;
use env_logger::Env;
use eyre::Result;
use super_soaker::{
    article_generator::generate_and_publish_batch, link_tracker::track_existing_links,
    response_publisher::publish_responses, setting_ingester::ingest_settings,
};

#[derive(Debug, Parser)]
enum Cli {
    GenerateBatch,
    TrackLinks,
    PublishResponses,
    IngestSettings,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    env_logger::init_from_env(Env::default().default_filter_or("info"));

    let database_url = env::var("DATABASE_URL")?;
    let mut conn = PgConnection::establish(&database_url)?;

    let cli = Cli::parse();

    match cli {
        Cli::GenerateBatch => generate_and_publish_batch(&mut conn).await,
        Cli::TrackLinks => track_existing_links(&mut conn).await,
        Cli::PublishResponses => publish_responses(&mut conn).await,
        Cli::IngestSettings => ingest_settings(&mut conn).await,
    }
}

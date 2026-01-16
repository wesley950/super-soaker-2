use std::{env, io::stdin, path::PathBuf};

use crate::{Publisher, models::Response, schema::responses};
use diesel::{ExpressionMethods, PgConnection, QueryDsl, RunQueryDsl};
use eyre::Result;
use uuid::Uuid;

pub async fn publish_responses(conn: &mut PgConnection) -> Result<()> {
    log::info!("Type the label of the desired configuration then press Enter.");
    let mut label = String::new();
    std::io::stdin().read_line(&mut label)?;
    label = label.trim().to_string();

    log::info!("Type one response id in each line then press Control + D to submit.");
    let input = std::io::read_to_string(stdin())?;
    let response_ids = input
        .trim()
        .split("\n")
        .map(|s| Uuid::parse_str(s))
        .collect::<Result<Vec<_>, _>>()?;

    let responses_left = responses::table
        .filter(responses::id.eq_any(&response_ids))
        .load::<Response>(conn)?;

    let secrets_dir = env::var("SECRETS_DIR").unwrap_or("secrets".to_string());
    let mut path = PathBuf::from(secrets_dir);
    path.push(format!("{}.json", label));

    let secret_json = std::fs::read_to_string(path)?;
    let mut publisher = serde_json::from_str::<Publisher>(&secret_json)?;

    let results = responses_left
        .into_iter()
        .map(|r| serde_json::from_str(&r.text))
        .collect::<Result<Vec<_>, _>>()?;

    publisher.publish(results).await?;

    Ok(())
}

use std::{env, path::PathBuf};

use diesel::{ExpressionMethods, PgConnection, QueryDsl, RunQueryDsl, SelectableHelper};
use eyre::Result;
use llm::{
    builder::{LLMBackend, LLMBuilder},
    chat::{ChatMessage, StructuredOutputFormat},
};
use schemars::schema_for;
use uuid::Uuid;

use crate::{
    Batch, HumanizedPostOutput, KeywordStrategy, PostOutput, Publisher, StructuredOutline,
    WrappedSchema,
    models::{self, Configuration},
    schema::{clusters, configurations, responses},
};

async fn generate_batch(config: &Configuration, conn: &mut PgConnection) -> Result<Batch> {
    log::info!("Generating batch...");

    let schema = schema_for!(Batch);
    let schema_json = serde_json::to_string_pretty(&WrappedSchema {
        name: "Batch".to_string(),
        schema,
    })?;
    let structured_output_format: StructuredOutputFormat = serde_json::from_str(&schema_json)?;

    let clusters = clusters::table
        .filter(clusters::configuration_id.eq(&config.id))
        .select(models::Cluster::as_select())
        .load::<models::Cluster>(conn)?
        .into_iter()
        .map(|cluster| serde_json::to_string_pretty(&cluster))
        .collect::<Result<Vec<_>, _>>()?;
    let existing_clusters = clusters.join("\n");

    let api_key = env::var("OPENAI_API_KEY")?;
    let system_msg = format!(
        "{}\n\nExisting clusters:\n{existing_clusters}",
        config.seeder_prompt
    );
    let llm = LLMBuilder::new()
        .backend(LLMBackend::OpenAI)
        .api_key(api_key)
        .model("gpt-4.1")
        .max_tokens(10240)
        .system(system_msg)
        .schema(structured_output_format)
        .build()?;
    let messages = vec![ChatMessage::user().content("Generate a new batch.").build()];
    let response = llm.chat(&messages).await?;
    let response_text = response.text().ok_or(eyre::eyre!(
        "The response from the LLM did not contain text."
    ))?;

    let batch = serde_json::from_str::<Batch>(&response_text)?;

    Ok(batch)
}

async fn process_batch(
    config: &Configuration,
    batch: &Batch,
    conn: &mut PgConnection,
) -> Result<Vec<serde_json::Value>> {
    log::info!("Processing batch...");

    let mut results = vec![];
    let api_key = env::var("OPENAI_API_KEY")?;

    for (cluster, idx) in batch.clusters.iter().zip(0..batch.clusters.len()) {
        log::info!(
            "Processing cluster {idx}/{} (\"{}\")",
            batch.clusters.len(),
            cluster.content_topic
        );

        let mut context = vec![];
        let cluster_id = Uuid::new_v4();
        let cluster_json_value = serde_json::to_value(cluster)?;

        diesel::insert_into(clusters::table)
            .values((
                clusters::id.eq(&cluster_id),
                clusters::configuration_id.eq(&config.id),
                clusters::content.eq(&cluster_json_value),
            ))
            .execute(conn)?;

        if let Some(strategy_refiner_prompt) = &config.strategy_refiner_prompt {
            log::debug!("Entering strategy refiner block.");

            let schema = schema_for!(KeywordStrategy);
            let schema_json = serde_json::to_string_pretty(&WrappedSchema {
                name: "KeywordStrategy".to_string(),
                schema,
            })?;
            let structured_output_format: StructuredOutputFormat =
                serde_json::from_str(&schema_json)?;
            let message_json = serde_json::to_string_pretty(&cluster)?;

            let llm = LLMBuilder::new()
                .backend(LLMBackend::OpenAI)
                .api_key(&api_key)
                .model("gpt-4.1")
                .max_tokens(10240)
                .system(strategy_refiner_prompt)
                .schema(structured_output_format)
                .build()?;
            let messages = vec![ChatMessage::user().content(&message_json).build()];
            let response = llm.chat(&messages).await?;
            let response_text = response
                .text()
                .ok_or(eyre::eyre!("The LLM response did not contain any text."))?;

            diesel::insert_into(responses::table)
                .values((
                    responses::cluster_id.eq(&cluster_id),
                    responses::text.eq(&response_text),
                ))
                .execute(conn)?;

            context.append(&mut vec![
                ChatMessage::user().content(strategy_refiner_prompt).build(),
                ChatMessage::user().content(message_json).build(),
                ChatMessage::assistant().content(response_text).build(),
            ]);
        }

        if let Some(outliner_prompt) = &config.outliner_prompt {
            log::debug!("Entering outliner block.");

            let schema = schema_for!(StructuredOutline);
            let schema_json = serde_json::to_string_pretty(&WrappedSchema {
                name: "StructuredOutline".to_string(),
                schema,
            })?;
            let structured_output_format: StructuredOutputFormat =
                serde_json::from_str(&schema_json)?;

            let llm = LLMBuilder::new()
                .backend(LLMBackend::OpenAI)
                .api_key(&api_key)
                .model("gpt-4.1")
                .max_tokens(10240)
                .schema(structured_output_format)
                .build()?;

            context.push(ChatMessage::user().content(outliner_prompt).build());

            let response = llm.chat(&context).await?;
            let response_text = response
                .text()
                .ok_or(eyre::eyre!("The LLM response did not contain any text."))?;

            diesel::insert_into(responses::table)
                .values((
                    responses::cluster_id.eq(&cluster_id),
                    responses::text.eq(&response_text),
                ))
                .execute(conn)?;

            context.push(ChatMessage::assistant().content(response_text).build());
        }

        let post_json_value = {
            log::debug!("Entering writer block.");

            let schema = schema_for!(PostOutput);
            let schema_json = serde_json::to_string_pretty(&WrappedSchema {
                name: "PostOutput".to_string(),
                schema,
            })?;
            let structured_output_format: StructuredOutputFormat =
                serde_json::from_str(&schema_json)?;

            let llm = LLMBuilder::new()
                .backend(LLMBackend::OpenAI)
                .api_key(&api_key)
                .model("gpt-4.1")
                .max_tokens(10240)
                .schema(structured_output_format)
                .build()?;

            context.push(ChatMessage::user().content(&config.writer_prompt).build());

            let response = llm.chat(&context).await?;
            let response_text = response
                .text()
                .ok_or(eyre::eyre!("The LLM response did not contain any text."))?;

            diesel::insert_into(responses::table)
                .values((
                    responses::cluster_id.eq(&cluster_id),
                    responses::text.eq(&response_text),
                ))
                .execute(conn)?;

            context.push(ChatMessage::assistant().content(&response_text).build());

            let json_value = serde_json::from_str::<serde_json::Value>(&response_text)?;
            json_value
        };

        if let Some(humanizer_prompt) = &config.humanizer_prompt {
            log::debug!("Entering humanizer block.");

            let schema = schema_for!(HumanizedPostOutput);
            let schema_json = serde_json::to_string_pretty(&WrappedSchema {
                name: "HumanizedPostOutput".to_string(),
                schema,
            })?;
            let structured_output_format: StructuredOutputFormat =
                serde_json::from_str(&schema_json)?;

            let llm = LLMBuilder::new()
                .backend(LLMBackend::OpenAI)
                .api_key(&api_key)
                .model("gpt-4.1")
                .max_tokens(10240)
                .schema(structured_output_format)
                .build()?;

            context.push(ChatMessage::user().content(humanizer_prompt).build());

            let response = llm.chat(&context).await?;
            let response_text = response
                .text()
                .ok_or(eyre::eyre!("The LLM response did not contain any text."))?;

            diesel::insert_into(responses::table)
                .values((
                    responses::cluster_id.eq(&cluster_id),
                    responses::text.eq(&response_text),
                ))
                .execute(conn)?;

            context.push(ChatMessage::assistant().content(&response_text).build());

            let json_value = serde_json::from_str::<serde_json::Value>(&response_text)?;
            results.push(json_value); // push the final state of the processing
        } else {
            results.push(post_json_value); // no humanizing step, so use the post json as is
        }
    }

    Ok(results)
}

async fn publish(config: &Configuration, results: Vec<serde_json::Value>) -> Result<()> {
    log::info!("Publishing...");

    let secrets_dir = env::var("SECRETS_DIR").unwrap_or("secrets".to_string());
    let mut path = PathBuf::from(secrets_dir);
    path.push(format!("{}.json", config.label));

    let secret_json = std::fs::read_to_string(path)?;
    let mut publisher = serde_json::from_str::<Publisher>(&secret_json)?;

    publisher.publish(results).await?;

    Ok(())
}

async fn run_repetition(
    repetition: i32,
    config: &Configuration,
    conn: &mut PgConnection,
) -> Result<()> {
    log::info!(
        "Running repetition {repetition}/{} for configuration \"{}\".",
        config.repetitions,
        config.label
    );

    let batch = generate_batch(&config, conn).await?;
    let results = process_batch(config, &batch, conn).await?;
    publish(config, results).await?;

    Ok(())
}

pub async fn generate_and_publish_batch(conn: &mut PgConnection) -> Result<()> {
    let configs = configurations::table
        .select(Configuration::as_select())
        .load::<Configuration>(conn)?;
    log::debug!("Found {} configurations.", configs.len());

    for config in configs {
        log::info!(
            "Running {} repetitions for {}",
            config.repetitions,
            config.label
        );

        for repetition in 0..config.repetitions {
            run_repetition(repetition, &config, conn).await?;
        }
    }

    Ok(())
}

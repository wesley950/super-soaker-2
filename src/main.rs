use std::{env, path::PathBuf};

use article_generator::{
    Batch, HumanizedPostOutput, KeywordStrategy, PostOutput, Secret, StructuredOutline,
    WrappedSchema,
    models::{self, Configuration},
    schema::{clusters, configurations, responses},
};
use chrono::{Days, Local};
use diesel::{
    Connection, ExpressionMethods, PgConnection, QueryDsl, RunQueryDsl, SelectableHelper,
};
use dotenvy::dotenv;
use env_logger::Env;
use eyre::Result;
use llm::{
    builder::{LLMBackend, LLMBuilder},
    chat::{ChatMessage, StructuredOutputFormat},
};
use schemars::schema_for;
use serde_json::json;
use uuid::Uuid;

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
    let secret = serde_json::from_str::<Secret>(&secret_json)?;

    log::debug!("Has Wordpress secret: {}", secret.wordpress.is_some());
    log::debug!("Has Hubspot secret: {}", secret.hubspot.is_some());

    const POSTS_PER_DAY: u64 = 4;

    let start_of_posting = Local::now();
    let client = reqwest::Client::new();
    let count = results.len();

    for (result, idx) in results.into_iter().zip(0..count) {
        let post = serde_json::from_value::<PostOutput>(result)?;

        log::debug!("Publishing {idx}/{} (\"{}\")", count, post.title);

        if let Some(wordpress_credentials) = &secret.wordpress {
            let delta_days = idx as u64 / POSTS_PER_DAY;
            let publish_date = start_of_posting.checked_add_days(Days::new(delta_days));

            let body = json!({
                "title": post.title,
                "slug": post.slug,
                "content": post.full_article,
                "meta": {
                    "description": post.meta_description
                },
                "status": "future",
                "date_gmt": publish_date
            });

            let response = client
                .post(&wordpress_credentials.url)
                .json(&body)
                .basic_auth(
                    &wordpress_credentials.user,
                    Some(&wordpress_credentials.password),
                )
                .send()
                .await?;

            response.error_for_status()?;
        }

        if let Some(hubspot_credentials) = &secret.hubspot {
            let publish_date = Local::now().checked_sub_days(Days::new(14));
            let body = json!({
                "publishDate": publish_date,
                "language": "en",
                "metaDescription": post.meta_description,
                "htmlTitle": post.title,
                "name": post.title,
                "slug": post.slug,
                "postBody": post.full_article,
                "blogAuthorId": hubspot_credentials.blog_author_id,
                "contentGroupId":hubspot_credentials.content_group_id,
                "useFeaturedImage":false,
                "created":publish_date,
                "state": "PUBLISHED"
            });

            let response = client
                .post("https://api.hubapi.com/cms/v3/blogs/posts")
                .json(&body)
                .bearer_auth(&hubspot_credentials.access_token)
                .send()
                .await?;

            response.error_for_status()?;
        }
    }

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

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    env_logger::init_from_env(Env::default().default_filter_or("info"));

    let database_url = env::var("DATABASE_URL")?;
    let mut conn = PgConnection::establish(&database_url)?;

    let configs = configurations::table
        .select(Configuration::as_select())
        .load::<Configuration>(&mut conn)?;
    log::debug!("Found {} configurations.", configs.len());

    for config in configs {
        log::info!(
            "Running {} repetitions for {}",
            config.repetitions,
            config.label
        );

        for repetition in 0..config.repetitions {
            run_repetition(repetition, &config, &mut conn).await?;
        }
    }

    Ok(())
}

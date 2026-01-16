use chrono::{Days, Utc};
use eyre::Result;
use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};

use crate::backends::{Backend, hubspot::Hubspot, wordpress::Wordpress};

#[derive(Debug, Serialize)]
pub struct WrappedSchema {
    pub name: String,
    pub schema: Schema,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct Cluster {
    batch_category: String,
    pub content_topic: String,
    target_keywords: Vec<String>,
    content_angle: String,
    related_subtopics: Vec<String>,
    length_guidance: Option<String>,
    content_review_risk: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct Batch {
    pub clusters: Vec<Cluster>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type")]
pub struct PostOutput {
    pub title: String,
    pub meta_description: String,
    pub slug: String,
    pub full_article: String,
    internal_link_anchors: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type")]
pub struct HumanizedPostOutput {
    #[serde(flatten)]
    original: PostOutput,
    keyword_compliance_issues: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type")]
pub struct KeywordStrategy {
    target_keyword: String,
    variants: Vec<String>,
    extensions: Vec<String>,
    supporting_terms: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct Subsection {
    heading: String,
    annotation: String,
    keywords_used: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct Outline {
    heading: String,
    annotation: String,
    keywords_used: Vec<String>,
    subsections: Vec<Subsection>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type")]
pub struct StructuredOutline {
    title: String,
    meta_description_hint: String,
    slug_suggestion: String,
    outline: Outline,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Publisher {
    pub wordpress: Option<Wordpress>,
    pub hubspot: Option<Hubspot>,
}

impl Publisher {
    pub async fn publish(self: &mut Self, results: Vec<serde_json::Value>) -> Result<()> {
        const POSTS_PER_DAY: u64 = 4;

        let start_of_posting = Utc::now();
        let client = reqwest::Client::new();
        let count = results.len();

        for (result, idx) in results.into_iter().zip(0..count) {
            let post = serde_json::from_value::<PostOutput>(result)?;

            log::debug!("Publishing {idx}/{} (\"{}\")", count, post.title);

            if let Some(wordpress) = &self.wordpress {
                let delta_days = idx as u64 / POSTS_PER_DAY;
                let publish_date = start_of_posting.checked_add_days(Days::new(delta_days));

                wordpress
                    .publish(
                        &post.title,
                        &post.slug,
                        &post.full_article,
                        &post.meta_description,
                        publish_date,
                        &client,
                    )
                    .await?;
            }

            if let Some(hubspot) = &self.hubspot {
                let publish_date = Utc::now().checked_sub_days(Days::new(14));

                hubspot
                    .publish(
                        &post.title,
                        &post.slug,
                        &post.full_article,
                        &post.meta_description,
                        publish_date,
                        &client,
                    )
                    .await?;
            }
        }

        Ok(())
    }
}

pub mod article_generator;
pub mod backends;
pub mod link_tracker;
pub mod models;
pub mod response_publisher;
pub mod schema;
pub mod setting_ingester;

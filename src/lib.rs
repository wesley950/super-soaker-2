use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};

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
pub struct WordpressSecret {
    pub user: String,
    pub password: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct HubspotSecret {
    pub access_token: String,
    pub blog_author_id: String,
    pub content_group_id: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Secret {
    pub wordpress: Option<WordpressSecret>,
    pub hubspot: Option<HubspotSecret>,
}

pub mod models;
pub mod schema;

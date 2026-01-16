use chrono::{DateTime, Utc};
use eyre::Result;

pub struct Post {
    id: i64,
    url: String,
    title: String,
    content: String,
}

pub trait Backend {
    fn publish(
        &self,
        title: &str,
        slug: &str,
        content: &str,
        meta_description: &str,
        publish_date: Option<DateTime<Utc>>,
        client: &reqwest::Client,
    ) -> impl Future<Output = Result<Post>>;
    fn list_posts(
        &self,
        page: u32,
        client: &reqwest::Client,
    ) -> impl Future<Output = Result<Vec<Post>>>;
    fn update_post_content(
        &self,
        post_id: &str,
        new_content: String,
        client: &reqwest::Client,
    ) -> impl Future<Output = Result<Post>>;
}

pub mod hubspot;
pub mod wordpress;

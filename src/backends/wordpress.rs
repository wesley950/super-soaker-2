use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::backends::{Backend, Post};

#[derive(Debug, Deserialize, Serialize)]
pub struct Wordpress {
    pub user: String,
    pub password: String,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct RenderedString {
    rendered: String,
}

#[derive(Debug, Deserialize)]
struct WordpressPost {
    id: i64,
    link: String,
    title: RenderedString,
    content: RenderedString,
}

impl From<WordpressPost> for Post {
    fn from(value: WordpressPost) -> Self {
        Self {
            id: value.id,
            url: value.link,
            title: value.title.rendered,
            content: value.content.rendered,
        }
    }
}

impl Backend for Wordpress {
    async fn publish(
        &self,
        title: &str,
        slug: &str,
        content: &str,
        meta_description: &str,
        publish_date: Option<DateTime<Utc>>,
        client: &reqwest::Client,
    ) -> eyre::Result<Post> {
        let body = json!({
            "title": title,
            "slug": slug,
            "content": content,
            "meta": {
                "description": meta_description
            },
            "status": "future",
            "date_gmt": publish_date
        });

        let response = client
            .post(&self.url)
            .json(&body)
            .basic_auth(&self.user, Some(&self.password))
            .send()
            .await?
            .json::<WordpressPost>()
            .await?
            .into();

        Ok(response)
    }

    async fn list_posts(&self, page: u32, client: &reqwest::Client) -> eyre::Result<Vec<Post>> {
        let response = client
            .get(format!("{}/posts", self.url))
            .query(&[("page", page), ("per_page", 100_u32)])
            .send()
            .await?
            .json::<Vec<WordpressPost>>()
            .await?
            .into_iter()
            .map(|v| v.into())
            .collect::<Vec<Post>>();

        Ok(response)
    }

    async fn update_post_content(
        &self,
        post_id: &str,
        new_content: String,
        client: &reqwest::Client,
    ) -> eyre::Result<Post> {
        let body = json!({
            "content": new_content,
            "status": "publish"
        });

        let response = client
            .post(format!("{}/posts/{post_id}", self.url))
            .json(&body)
            .basic_auth(&self.user, Some(&self.password))
            .send()
            .await?
            .json::<WordpressPost>()
            .await?
            .into();

        Ok(response)
    }
}

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::backends::{Backend, Post};

#[derive(Debug, Deserialize, Serialize)]
pub struct Hubspot {
    pub access_token: String,
    pub blog_author_id: String,
    pub content_group_id: String,
}

#[derive(Debug, Deserialize)]
struct HubspotPost {
    id: i64,
    url: String,
    html_title: String,
    post_body: String,
}

impl From<HubspotPost> for Post {
    fn from(value: HubspotPost) -> Self {
        Self {
            id: value.id,
            url: value.url,
            title: value.html_title,
            content: value.post_body,
        }
    }
}

#[derive(Debug, Deserialize)]
struct HubspotPostList {
    objects: Vec<HubspotPost>,
}

impl Backend for Hubspot {
    async fn list_posts(&self, page: u32, client: &reqwest::Client) -> eyre::Result<Vec<Post>> {
        let response = client
            .get("https://api.hubapi.com/content/api/v2/blog-posts")
            .query(&[("limit", 300_u32), ("page", page)])
            .bearer_auth(&self.access_token)
            .send()
            .await?
            .json::<HubspotPostList>()
            .await?
            .objects
            .into_iter()
            .map(|hp| hp.into())
            .collect();

        Ok(response)
    }

    async fn publish(
        &self,
        title: &str,
        slug: &str,
        content: &str,
        meta_description: &str,
        publish_date: Option<chrono::DateTime<chrono::Utc>>,
        client: &reqwest::Client,
    ) -> eyre::Result<Post> {
        let body = json!({
            "publishDate": publish_date,
            "language": "en",
            "metaDescription": meta_description,
            "htmlTitle": title,
            "name": title,
            "slug": slug,
            "postBody": content,
            "blogAuthorId": &self.blog_author_id,
            "contentGroupId": &self.content_group_id,
            "useFeaturedImage": false,
            "created": publish_date,
            "state": "PUBLISHED"
        });

        let response = client
            .post("https://api.hubapi.com/cms/v3/blogs/posts")
            .json(&body)
            .bearer_auth(&self.access_token)
            .send()
            .await?
            .json::<HubspotPost>()
            .await?
            .into();

        Ok(response)
    }

    async fn update_post_content(
        &self,
        post_id: &str,
        new_content: String,
        client: &reqwest::Client,
    ) -> eyre::Result<Post> {
        let body = json!({
            "post_body": new_content,
            "publish_immediately": true
        });

        let response = client
            .put(format!(
                "https://api.hubapi.com/content/api/v2/blog-posts/{post_id}"
            ))
            .json(&body)
            .send()
            .await?
            .json::<HubspotPost>()
            .await?
            .into();

        client
            .post(format!(
                "https://api.hubapi.com/content/api/v2/blog-posts/{post_id}/publish-action"
            ))
            .json(&json!({
                "action": "schedule-publish"
            }))
            .send()
            .await?
            .error_for_status()?;

        Ok(response)
    }
}

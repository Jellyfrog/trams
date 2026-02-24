use std::sync::Arc;

use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use tracing::{debug, warn};

use crate::auth::AuthManager;
use crate::error::{Result, TramsError};
use crate::models::GraphResponse;

const GRAPH_BASE: &str = "https://graph.microsoft.com/v1.0";
const MAX_RETRIES: u32 = 3;

/// HTTP client wrapper for Microsoft Graph API.
pub struct GraphClient {
    http: reqwest::Client,
    auth: Arc<AuthManager>,
}

impl GraphClient {
    pub fn new(auth: Arc<AuthManager>) -> Self {
        Self {
            http: reqwest::Client::new(),
            auth,
        }
    }

    /// Make an authenticated GET request to a Graph API endpoint.
    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.request(Method::GET, path, Option::<&()>::None).await
    }

    /// Make an authenticated POST request with a JSON body.
    pub async fn post<T: DeserializeOwned, B: serde::Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        self.request(Method::POST, path, Some(body)).await
    }

    /// Make an authenticated PATCH request with a JSON body.
    pub async fn patch<T: DeserializeOwned, B: serde::Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        self.request(Method::PATCH, path, Some(body)).await
    }

    /// Make an authenticated POST request that expects 204 No Content.
    pub async fn post_no_content<B: serde::Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let url = self.build_url(path);
        let token = self.auth.access_token().await?;

        let resp = self
            .http
            .post(&url)
            .bearer_auth(&token)
            .json(body)
            .send()
            .await?;
        let status = resp.status();
        debug!("POST {url} -> {status}");

        if status.is_success() || status == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            let body = resp.text().await.unwrap_or_default();
            debug!("POST {url} response body: {body}");
            Err(TramsError::GraphApi {
                status: status.as_u16(),
                message: body,
            })
        }
    }

    /// Make an authenticated PATCH request that expects 204 No Content.
    pub async fn patch_no_content<B: serde::Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let url = self.build_url(path);
        let token = self.auth.access_token().await?;

        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&token)
            .json(body)
            .send()
            .await?;
        let status = resp.status();
        debug!("PATCH {url} -> {status}");

        if status.is_success() || status == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            let body = resp.text().await.unwrap_or_default();
            debug!("PATCH {url} response body: {body}");
            Err(TramsError::GraphApi {
                status: status.as_u16(),
                message: body,
            })
        }
    }

    /// Make an authenticated DELETE request.
    pub async fn delete(&self, path: &str) -> Result<()> {
        let url = self.build_url(path);
        let token = self.auth.access_token().await?;

        let resp = self.http.delete(&url).bearer_auth(&token).send().await?;
        let status = resp.status();
        debug!("DELETE {url} -> {status}");

        if status.is_success() || status == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            let body = resp.text().await.unwrap_or_default();
            debug!("DELETE {url} response body: {body}");
            Err(TramsError::GraphApi {
                status: status.as_u16(),
                message: body,
            })
        }
    }

    /// Fetch raw bytes from a URL (for images, files, etc.).
    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let url = self.build_url(url);
        let token = self.auth.access_token().await?;

        let resp = self.http.get(&url).bearer_auth(&token).send().await?;
        let status = resp.status();
        debug!("GET (bytes) {url} -> {status}");

        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            debug!("GET (bytes) {url} response body: {body}");
            return Err(TramsError::GraphApi {
                status: status.as_u16(),
                message: body,
            });
        }

        Ok(resp.bytes().await?.to_vec())
    }

    /// Fetch all pages of a paginated response.
    pub async fn get_all_pages<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>> {
        let mut items = Vec::new();
        let mut url = self.build_url(path);
        let mut page_num = 0u32;

        loop {
            let token = self.auth.access_token().await?;
            let resp = self.http.get(&url).bearer_auth(&token).send().await?;

            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            debug!("GET {url} -> {status} ({} bytes)", body.len());

            if !status.is_success() {
                debug!("GET {url} response body: {body}");
                return Err(TramsError::GraphApi {
                    status: status.as_u16(),
                    message: body,
                });
            }

            let page: GraphResponse<T> = serde_json::from_str(&body)?;
            let count = page.value.len();
            items.extend(page.value);
            page_num += 1;

            match page.next_link {
                Some(next) => {
                    debug!("Page {page_num}: {count} items, fetching next page");
                    url = next;
                }
                None => {
                    debug!(
                        "Page {page_num}: {count} items, no more pages (total: {})",
                        items.len()
                    );
                    break;
                }
            }
        }

        Ok(items)
    }

    async fn request<T: DeserializeOwned, B: serde::Serialize>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<T> {
        let url = self.build_url(path);
        let mut retries = 0;

        loop {
            let token = self.auth.access_token().await?;
            let mut req = self.http.request(method.clone(), &url).bearer_auth(&token);

            if let Some(b) = body {
                req = req.json(b);
            }

            let resp = req.send().await?;
            let status = resp.status();

            if status == StatusCode::TOO_MANY_REQUESTS && retries < MAX_RETRIES {
                let retry_after = resp
                    .headers()
                    .get("Retry-After")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(2u64.pow(retries + 1));

                warn!(
                    "Rate limited, retrying after {retry_after}s (attempt {retries}/{MAX_RETRIES})"
                );
                tokio::time::sleep(std::time::Duration::from_secs(retry_after)).await;
                retries += 1;
                continue;
            }

            let response_body = resp.text().await.unwrap_or_default();
            debug!("{method} {url} -> {status} ({} bytes)", response_body.len());

            if !status.is_success() {
                debug!("{method} {url} response body: {response_body}");
                return Err(TramsError::GraphApi {
                    status: status.as_u16(),
                    message: response_body,
                });
            }

            return Ok(serde_json::from_str(&response_body)?);
        }
    }

    fn build_url(&self, path: &str) -> String {
        if path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{GRAPH_BASE}{path}")
        }
    }
}

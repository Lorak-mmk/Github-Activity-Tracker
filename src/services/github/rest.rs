use anyhow::{Context, Result};
use reqwest::{Client, Response, StatusCode, header};
use serde::de::DeserializeOwned;
use std::time::Duration;

#[derive(Clone)]
pub struct Github {
    client: Client,
    token: String,
    pub api_base: String,
    verbose: bool,
}

impl Github {
    pub fn new(token: String) -> Result<Self> {
        Self::with_verbosity(token, false)
    }

    pub fn with_verbosity(token: String, verbose: bool) -> Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/vnd.github+json"),
        );
        let client = Client::builder()
            .default_headers(headers)
            .user_agent("github-activity-cli/0.1.0")
            .timeout(Duration::from_secs(30))
            .build()
            .context("building reqwest client")?;

        Ok(Self {
            client,
            token,
            api_base: "https://api.github.com".to_string(),
            verbose,
        })
    }

    pub fn verbose(&self) -> bool {
        self.verbose
    }

    fn log_request(&self, method: &str, url: &str) {
        if self.verbose {
            eprintln!("[API] {} {}", method, url);
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let url = format!(
            "{}/{}",
            self.api_base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        self.log_request("GET", &url);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&self.token)
            .send()
            .await
            .context("performing GET")?;
        Self::handle_response(resp).await
    }

    pub async fn get_preview<T: DeserializeOwned>(&self, path: &str, accept: &str) -> Result<T> {
        let url = format!(
            "{}/{}",
            self.api_base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        self.log_request("GET", &url);
        let resp = self
            .client
            .get(&url)
            .header(header::ACCEPT, accept)
            .bearer_auth(&self.token)
            .send()
            .await
            .context("performing GET (preview)")?;
        Self::handle_response(resp).await
    }

    pub async fn get_absolute<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        self.log_request("GET", url);
        let resp = self
            .client
            .get(url)
            .bearer_auth(&self.token)
            .send()
            .await
            .context("performing absolute GET")?;
        Self::handle_response(resp).await
    }

    pub async fn whoami(&self) -> Result<crate::services::github::types::Viewer> {
        self.get("user").await
    }

    pub async fn rate_limit(&self) -> Result<crate::services::github::types::RateLimit> {
        self.get("rate_limit").await
    }

    pub async fn user_events(
        &self,
        user: &str,
    ) -> Result<Vec<crate::services::github::types::Event>> {
        let path = format!("users/{}/events", user);
        self.get(&path).await
    }

    /// Fetch user events with pagination (up to max_pages, default 3 for 300 events max)
    pub async fn user_events_paginated(
        &self,
        user: &str,
        max_pages: usize,
    ) -> Result<Vec<crate::services::github::types::Event>> {
        let mut all_events = Vec::new();
        for page in 1..=max_pages {
            let path = format!("users/{}/events?per_page=100&page={}", user, page);
            let events: Vec<crate::services::github::types::Event> = self.get(&path).await?;
            let is_last = events.len() < 100;
            all_events.extend(events);
            if is_last {
                break;
            }
        }
        Ok(all_events)
    }

    /// List pull requests for a specific branch
    /// owner: repo owner, repo: repo name, branch: branch name (without refs/heads/)
    pub async fn list_pulls_for_branch(
        &self,
        owner: &str,
        repo: &str,
        branch: &str,
    ) -> Result<Vec<crate::services::github::types::PullRequestItem>> {
        // head format is owner:branch
        let path = format!(
            "repos/{}/{}/pulls?head={}:{}&state=all&per_page=10",
            owner, repo, owner, branch
        );
        self.get(&path).await
    }

    async fn handle_response<T: DeserializeOwned>(resp: Response) -> Result<T> {
        let status = resp.status();
        let bytes = resp.bytes().await.context("reading response body")?;
        if status.is_success() {
            let parsed = serde_json::from_slice(&bytes).context("parsing response json")?;
            return Ok(parsed);
        }
        if status == StatusCode::UNAUTHORIZED {
            anyhow::bail!("GitHub: unauthorized (401). Check token/scopes.");
        }
        if status == StatusCode::FORBIDDEN {
            anyhow::bail!("GitHub: forbidden (403). Rate limit or scope issue.");
        }
        if status == StatusCode::NOT_FOUND {
            anyhow::bail!("GitHub: not found (404).");
        }
        let text = String::from_utf8_lossy(&bytes);
        anyhow::bail!("GitHub error {}: {}", status, text);
    }
}

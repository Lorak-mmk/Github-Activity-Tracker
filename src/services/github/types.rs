use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Viewer {
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct RateLimit {
    pub resources: RateLimitResources,
}

#[derive(Debug, Deserialize)]
pub struct RateLimitResources {
    pub core: Rate,
    pub graphql: Option<Rate>,
    pub search: Option<Rate>,
}

#[derive(Debug, Deserialize)]
pub struct Rate {
    pub remaining: i64,
    pub limit: i64,
    pub reset: i64,
}

#[derive(Debug, Deserialize)]
pub struct Event {
    pub id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub repo: Option<EventRepo>,
    pub payload: Option<serde_json::Value>,
    pub created_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EventRepo {
    pub name: String,
}

/// Pull request from the list PRs endpoint
#[derive(Debug, Deserialize)]
pub struct PullRequestItem {
    pub id: u64,
    pub number: u64,
    pub title: String,
    pub html_url: String,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
    pub user: Option<PullRequestUser>,
    pub head: Option<PullRequestHead>,
}

#[derive(Debug, Deserialize)]
pub struct PullRequestUser {
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct PullRequestHead {
    #[serde(rename = "ref")]
    pub branch_ref: String,
}

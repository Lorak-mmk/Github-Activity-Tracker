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

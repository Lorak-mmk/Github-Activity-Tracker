use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ActivityKind {
    IssueOpened,
    IssueComment,
    PROpened,
    PRPushed,
    PRReview,
    PRComment,
    CommitAuthored,
    CommitPushed,
    Discussion,
    DiscussionComment,
    Star,
    Fork,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity {
    pub id: String,
    pub kind: ActivityKind,
    pub repo: Option<String>,
    pub number: Option<u64>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub extra: HashMap<String, serde_json::Value>,
}

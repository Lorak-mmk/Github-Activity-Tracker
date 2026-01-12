use anyhow::Result;
use serde::Deserialize;

use super::Github;

#[derive(Debug, Deserialize)]
pub struct SearchItems<T> {
    pub items: Vec<T>,
}

#[derive(Debug, Deserialize)]
pub struct IssueItem {
    pub id: u64,
    pub number: u64,
    pub title: String,
    pub html_url: String,
    pub state: String,
    pub created_at: String,
    pub updated_at: String,
    pub repository_url: String,
    #[serde(default)]
    pub pull_request: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct CommentItem {
    pub id: u64,
    pub html_url: String,
    pub body: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub issue_url: Option<String>,
    pub pull_request_url: Option<String>,
    pub title: Option<String>,
    pub comments_url: Option<String>,
    pub repository_url: Option<String>,
    pub number: Option<u64>,
    pub author_association: Option<String>,
    pub url: Option<String>,
    pub pull_request_review_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct IssueCommentDetail {
    pub html_url: String,
    pub user: Option<UserRef>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UserRef {
    pub login: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommitItem {
    pub sha: String,
    pub html_url: String,
    pub commit: CommitInfo,
}

#[derive(Debug, Deserialize)]
pub struct CommitInfo {
    pub message: String,
    pub author: Option<CommitAuthor>,
}

#[derive(Debug, Deserialize)]
pub struct CommitAuthor {
    pub date: String,
}

impl Github {
    /// Search issues, fetching up to 100 results (single page)
    pub async fn search_issues(&self, query: &str) -> Result<SearchItems<IssueItem>> {
        let path = format!("search/issues?q={}&per_page=100", query);
        self.get(&path).await
    }

    /// Search issue comments, fetching up to 100 results (single page)  
    pub async fn search_issue_comments(&self, query: &str) -> Result<SearchItems<CommentItem>> {
        let path = format!("search/issues?q={}&per_page=100", query);
        self.get(&path).await
    }

    /// Search PR comments, fetching up to 100 results (single page)
    pub async fn search_pr_comments(&self, query: &str) -> Result<SearchItems<CommentItem>> {
        let path = format!("search/issues?q={}&per_page=100", query);
        self.get(&path).await
    }

    pub async fn search_commits(&self, query: &str) -> Result<SearchItems<CommitItem>> {
        let path = format!("search/commits?q={}&per_page=100", query);
        self.get_preview(&path, "application/vnd.github.cloak-preview")
            .await
    }
}

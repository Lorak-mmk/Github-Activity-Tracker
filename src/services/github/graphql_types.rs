use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ReviewSearchResponse {
    pub search: ReviewSearch,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSearch {
    pub page_info: PageInfo,
    pub nodes: Vec<Option<PullRequestNode>>, // nodes can be null
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PullRequestNode {
    pub id: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub repository: Repository,
    pub reviews: Option<ReviewConnection>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    pub name_with_owner: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewConnection {
    pub nodes: Option<Vec<Option<ReviewNode>>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewNode {
    pub id: String,
    pub body: Option<String>,
    pub submitted_at: Option<String>,
    pub state: Option<String>,
    pub url: Option<String>,
    pub author: Option<User>,
}

#[derive(Debug, Deserialize)]
pub struct User {
    pub login: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommitContributionsResponse {
    pub user: Option<CommitUser>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitUser {
    pub contributions_collection: Option<ContributionsCollection>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionsCollection {
    pub commit_contributions_by_repository: Vec<RepoCommitContrib>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoCommitContrib {
    pub repository: Repository,
    pub contributions: CommitConnection,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitConnection {
    pub nodes: Option<Vec<Option<CommitNode>>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitNode {
    pub commit: Option<CommitDetails>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetails {
    pub oid: String,
    pub url: Option<String>,
    pub message_headline: Option<String>,
    pub committed_date: Option<String>,
}

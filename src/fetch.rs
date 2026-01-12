use crate::cli::ActivityType;
use crate::model::{Activity, ActivityKind};
use crate::services::github::graphql_queries::{COMMIT_CONTRIBUTIONS_QUERY, REVIEWS_QUERY};
use crate::services::github::graphql_types::{
    CommitContributionsResponse, CommitDetails, PullRequestNode, ReviewNode, ReviewSearchResponse,
};
use crate::services::github::search::{CommentItem, IssueCommentDetail, IssueItem, SearchItems};
use crate::services::github::{Github, post_graphql_with_verbosity};
use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Utc};
use std::collections::HashMap;

/// Resolved comment details including the URL and timestamps
struct ResolvedComment {
    html_url: String,
    created_at: String,
    updated_at: String,
}

pub struct FetchConfig<'a> {
    pub user: &'a str,
    pub org: Option<&'a str>,
    pub repo: Option<&'a str>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub types: &'a [ActivityType],
    pub max_items: Option<usize>,
}

pub async fn fetch_activity(gh: &Github, cfg: FetchConfig<'_>) -> Result<Vec<Activity>> {
    let mut activities = Vec::new();
    let mut comment_cache: HashMap<String, ResolvedComment> = HashMap::new();
    let include = |t: ActivityType| cfg.types.is_empty() || cfg.types.contains(&t);

    // PRs opened
    if include(ActivityType::PROpened) {
        let q = build_issue_query(cfg.user, cfg.org, cfg.repo, cfg.since, cfg.until, true);
        let res: SearchItems<IssueItem> = gh.search_issues(&q).await?;
        for item in res.items {
            // Ignore items that are issues to avoid double-counting; this branch is for PRs
            if item.pull_request.is_none() {
                continue;
            }
            let activity = Activity {
                id: item.id.to_string(),
                kind: ActivityKind::PROpened,
                repo: extract_repo(&item.repository_url),
                number: Some(item.number),
                title: Some(item.title),
                url: Some(item.html_url),
                created_at: Some(item.created_at),
                updated_at: Some(item.updated_at),
                extra: Default::default(),
            };
            if !within_range(&activity, cfg.since, cfg.until) {
                continue;
            }
            activities.push(activity);
            if reached_max(&activities, cfg.max_items) {
                return Ok(activities);
            }
        }
    }

    // Issues opened
    if include(ActivityType::IssueOpened) {
        let q = build_issue_query(cfg.user, cfg.org, cfg.repo, cfg.since, cfg.until, false);
        let res: SearchItems<IssueItem> = gh.search_issues(&q).await?;
        for item in res.items {
            // Skip PRs in this branch; only issues
            if item.pull_request.is_some() {
                continue;
            }
            let activity = Activity {
                id: item.id.to_string(),
                kind: ActivityKind::IssueOpened,
                repo: extract_repo(&item.repository_url),
                number: Some(item.number),
                title: Some(item.title),
                url: Some(item.html_url),
                created_at: Some(item.created_at),
                updated_at: Some(item.updated_at),
                extra: Default::default(),
            };
            if !within_range(&activity, cfg.since, cfg.until) {
                continue;
            }
            activities.push(activity);
            if reached_max(&activities, cfg.max_items) {
                return Ok(activities);
            }
        }
    }

    // Issue comments
    if include(ActivityType::IssueComment) {
        let q = build_comment_query(cfg.user, cfg.org, cfg.repo, cfg.since, cfg.until, false);
        let res: SearchItems<CommentItem> = gh.search_issue_comments(&q).await?;
        for item in res.items {
            let parsed = item
                .issue_url
                .as_deref()
                .and_then(|u| parse_repo_and_number(u, "issues"));
            let repo = parsed
                .as_ref()
                .map(|(r, _)| r.clone())
                .or_else(|| parse_repo_from_html_url(&item.html_url))
                .or_else(|| {
                    item.issue_url
                        .as_ref()
                        .and_then(|u| u.split("/repos/").nth(1))
                        .map(|s| s.replace("/issues/", "/"))
                });
            // Use item.number directly if available, otherwise try to parse from URLs
            let number = item.number.or_else(|| parsed.map(|(_, n)| n)).or_else(|| {
                item.issue_url
                    .as_ref()
                    .and_then(|u| u.rsplit('/').next())
                    .and_then(|n| n.parse().ok())
            });
            // Skip if no actual comment by this user exists
            let Some(comment) = resolve_comment(gh, &mut comment_cache, &item, cfg.user).await
            else {
                continue;
            };

            let activity = Activity {
                id: item.id.to_string(),
                kind: ActivityKind::IssueComment,
                repo,
                number,
                title: item.title.clone().or_else(|| {
                    number
                        .map(|n| format!("Comment on #{}", n))
                        .or(Some("Comment".to_string()))
                }),
                url: Some(comment.html_url),
                // Use the comment's timestamps, not the issue's
                created_at: Some(comment.created_at),
                updated_at: Some(comment.updated_at),
                extra: Default::default(),
            };

            if !within_range(&activity, cfg.since, cfg.until) {
                continue;
            }
            activities.push(activity);
            if reached_max(&activities, cfg.max_items) {
                return Ok(activities);
            }
        }
    }

    // PR review comments (uses same search endpoint but filters type:pr)
    if include(ActivityType::PRComment) {
        let q = build_comment_query(cfg.user, cfg.org, cfg.repo, cfg.since, cfg.until, true);
        let res: SearchItems<CommentItem> = gh.search_pr_comments(&q).await?;
        for item in res.items {
            let parsed = item
                .pull_request_url
                .as_deref()
                .and_then(|u| parse_repo_and_number(u, "pulls"));
            let repo = parsed
                .as_ref()
                .map(|(r, _)| r.clone())
                .or_else(|| parse_repo_from_html_url(&item.html_url))
                .or_else(|| {
                    item.pull_request_url
                        .as_ref()
                        .and_then(|u| u.split("/repos/").nth(1))
                        .map(|s| s.replace("/pulls/", "/"))
                });
            // Use item.number directly if available, otherwise try to parse from URLs
            let number = item.number.or_else(|| parsed.map(|(_, n)| n)).or_else(|| {
                item.pull_request_url
                    .as_ref()
                    .and_then(|u| u.rsplit('/').next())
                    .and_then(|n| n.parse().ok())
            });
            // Skip if no actual comment by this user exists (e.g., PR appears due to review, not comment)
            let Some(comment) = resolve_comment(gh, &mut comment_cache, &item, cfg.user).await
            else {
                continue;
            };

            let activity = Activity {
                id: item.id.to_string(),
                kind: ActivityKind::PRComment,
                repo,
                number,
                title: item.title.clone().or_else(|| {
                    number
                        .map(|n| format!("Comment on #{}", n))
                        .or(Some("Comment".to_string()))
                }),
                url: Some(comment.html_url),
                // Use the comment's timestamps, not the PR's
                created_at: Some(comment.created_at),
                updated_at: Some(comment.updated_at),
                extra: Default::default(),
            };

            if !within_range(&activity, cfg.since, cfg.until) {
                continue;
            }
            activities.push(activity);
            if reached_max(&activities, cfg.max_items) {
                return Ok(activities);
            }
        }
    }

    // PR reviews (GraphQL) for reviews authored by the user
    if include(ActivityType::PRReview) {
        let mut cursor: Option<String> = None;
        loop {
            let vars = serde_json::json!({ "user": format!("reviewed-by:{} type:pr", cfg.user), "after": cursor });
            let data: ReviewSearchResponse = post_graphql_with_verbosity(
                gh.client(),
                gh.token(),
                REVIEWS_QUERY,
                vars,
                gh.verbose(),
            )
            .await?;
            for pr in data.search.nodes.into_iter().flatten() {
                if let Some(review_nodes) = pr.reviews.as_ref().and_then(|r| r.nodes.as_ref()) {
                    for review in review_nodes.iter().flatten() {
                        if let Some(author) = review.author.as_ref().and_then(|a| a.login.as_ref())
                            && author != cfg.user
                        {
                            continue;
                        }
                        let activity = review_to_activity(&pr, review);
                        if !within_range(&activity, cfg.since, cfg.until) {
                            continue;
                        }
                        activities.push(activity);
                        if reached_max(&activities, cfg.max_items) {
                            return Ok(activities);
                        }
                    }
                }
            }
            if !data.search.page_info.has_next_page {
                break;
            }
            cursor = data.search.page_info.end_cursor;
        }
    }

    // Commits via contributionsCollection (GraphQL) first, fallback to search/commits
    if include(ActivityType::CommitAuthored)
        && let (Some(since), Some(until)) = (cfg.since, cfg.until)
    {
        let vars = serde_json::json!({
            "login": cfg.user,
            "from": since.to_rfc3339(),
            "to": until.to_rfc3339(),
        });
        let mut have_commit = false;
        if let Ok(resp) = post_graphql_with_verbosity::<CommitContributionsResponse>(
            gh.client(),
            gh.token(),
            COMMIT_CONTRIBUTIONS_QUERY,
            vars,
            gh.verbose(),
        )
        .await
            && let Some(user) = resp.user
            && let Some(collection) = user.contributions_collection
        {
            for repo_contrib in collection.commit_contributions_by_repository {
                let repo_name = repo_contrib.repository.name_with_owner;
                if let Some(nodes) = repo_contrib.contributions.nodes {
                    for node in nodes.into_iter().flatten() {
                        if let Some(commit) = node.commit {
                            let activity = commit_to_activity(&repo_name, commit);
                            if !within_range(&activity, cfg.since, cfg.until) {
                                continue;
                            }
                            have_commit = true;
                            activities.push(activity);
                            if reached_max(&activities, cfg.max_items) {
                                return Ok(activities);
                            }
                        }
                    }
                }
            }
        }

        if !have_commit {
            // Skip commit search fallback to avoid 422 on qualifier-only queries; commits are less critical
        }
    }

    Ok(activities)
}

fn reached_max(activities: &[Activity], max: Option<usize>) -> bool {
    if let Some(max) = max {
        activities.len() >= max
    } else {
        false
    }
}

/// Resolves comment details for a user on a given issue/PR.
/// Returns the comment's html_url and timestamps if found.
async fn resolve_comment(
    gh: &Github,
    cache: &mut HashMap<String, ResolvedComment>,
    item: &CommentItem,
    user: &str,
) -> Option<ResolvedComment> {
    // Build a cache key that includes the user to avoid returning wrong user's comment
    let cache_key = item
        .comments_url
        .as_ref()
        .map(|url| format!("{}:{}", url, user));

    if let Some(cached) = cache_key.as_ref().and_then(|k| cache.get(k)) {
        return Some(ResolvedComment {
            html_url: cached.html_url.clone(),
            created_at: cached.created_at.clone(),
            updated_at: cached.updated_at.clone(),
        });
    }

    let api_url = item.comments_url.as_ref()?;
    // Fetch all comments on the issue/PR and find the one by this user
    if let Ok(comments) = gh.get_absolute::<Vec<IssueCommentDetail>>(api_url).await {
        for comment in comments {
            if comment
                .user
                .as_ref()
                .and_then(|u| u.login.as_ref())
                .map(|login| login.eq_ignore_ascii_case(user))
                .unwrap_or(false)
            {
                let resolved = ResolvedComment {
                    html_url: comment.html_url.clone(),
                    created_at: comment.created_at.clone(),
                    updated_at: comment.updated_at.clone(),
                };
                if let Some(key) = cache_key {
                    cache.insert(
                        key,
                        ResolvedComment {
                            html_url: comment.html_url,
                            created_at: comment.created_at,
                            updated_at: comment.updated_at,
                        },
                    );
                }
                return Some(resolved);
            }
        }
    }
    None
}

fn parse_timestamp(ts: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(ts)
        .map(|dt| dt.with_timezone(&Utc))
        .ok()
}

fn within_range(
    activity: &Activity,
    since: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
) -> bool {
    if since.is_none() && until.is_none() {
        return true;
    }
    let ts_str = activity
        .created_at
        .as_ref()
        .or(activity.updated_at.as_ref());
    let Some(ts_str) = ts_str else {
        return false;
    };
    let Some(ts) = parse_timestamp(ts_str) else {
        return false;
    };
    if let Some(since) = since
        && ts < since
    {
        return false;
    }
    if let Some(until) = until
        && ts > until
    {
        return false;
    }
    true
}

fn build_issue_query(
    user: &str,
    org: Option<&str>,
    repo: Option<&str>,
    since: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
    include_prs: bool,
) -> String {
    let mut q = String::new();
    if include_prs {
        q.push_str("is:pr");
    } else {
        q.push_str("is:issue");
    }
    q.push_str(&format!("+author:{}", user));
    if let Some(org) = org {
        q.push_str(&format!("+org:{}", org));
    }
    if let Some(repo) = repo {
        q.push_str(&format!("+repo:{}", repo));
    }
    if let Some(since) = since {
        q.push_str(&format!("+created:>={}", since.format("%Y-%m-%d")));
    }
    if let Some(until) = until {
        q.push_str(&format!("+created:<={}", until.format("%Y-%m-%d")));
    }
    q
}

fn build_comment_query(
    user: &str,
    org: Option<&str>,
    repo: Option<&str>,
    since: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
    for_prs: bool,
) -> String {
    let mut q = String::new();
    if for_prs {
        q.push_str("is:pr");
    } else {
        q.push_str("is:issue");
    }
    q.push_str(&format!("+commenter:{}", user));
    if let Some(org) = org {
        q.push_str(&format!("+org:{}", org));
    }
    if let Some(repo) = repo {
        q.push_str(&format!("+repo:{}", repo));
    }
    if let Some(since) = since {
        q.push_str(&format!("+updated:>={}", since.format("%Y-%m-%d")));
    }
    if let Some(until) = until {
        q.push_str(&format!("+updated:<={}", until.format("%Y-%m-%d")));
    }
    q
}

fn parse_repo_and_number(url: &str, marker: &str) -> Option<(String, u64)> {
    // Expect .../repos/<owner>/<name>/<marker>/<number>
    let parts: Vec<_> = url.split('/').collect();
    let marker_pos = parts.iter().position(|p| *p == marker)?;
    if marker_pos < 2 || marker_pos + 1 >= parts.len() {
        return None;
    }
    let owner = parts.get(marker_pos - 2)?;
    let name = parts.get(marker_pos - 1)?;
    let num = parts.get(marker_pos + 1)?.parse().ok()?;
    Some((format!("{}/{}", owner, name), num))
}

fn parse_repo_from_html_url(url: &str) -> Option<String> {
    let parts: Vec<_> = url.split('/').collect();
    if parts.len() >= 5 {
        Some(format!("{}/{}", parts[3], parts[4]))
    } else {
        None
    }
}

fn extract_repo(repository_url: &str) -> Option<String> {
    let segments: Vec<_> = repository_url
        .trim_end_matches("/issues")
        .trim_end_matches("/pulls")
        .split('/')
        .collect();
    if segments.len() < 2 {
        return None;
    }
    let repo = format!(
        "{}/{}",
        segments[segments.len() - 2],
        segments[segments.len() - 1]
    );
    Some(repo)
}

pub fn default_week_range_local() -> (DateTime<Utc>, DateTime<Utc>) {
    // Previous full Mon–Sun week in local time, converted to UTC
    let today_local = Local::now().date_naive();
    let weekday = today_local.weekday();
    let this_monday = today_local - Duration::days(weekday.num_days_from_monday() as i64);
    let start_day = this_monday - Duration::days(7);
    let end_day = this_monday - Duration::days(1); // last Sunday

    let start_local = Local
        .from_local_datetime(&start_day.and_hms_opt(0, 0, 0).expect("valid start of day"))
        .single()
        .expect("valid local start of week");
    let end_local = Local
        .from_local_datetime(&end_day.and_hms_opt(23, 59, 59).expect("valid end of day"))
        .single()
        .expect("valid local end of week");

    (
        start_local.with_timezone(&Utc),
        end_local.with_timezone(&Utc),
    )
}

fn review_to_activity(pr: &PullRequestNode, review: &ReviewNode) -> Activity {
    Activity {
        id: review.id.clone(),
        kind: ActivityKind::PRReview,
        repo: Some(pr.repository.name_with_owner.clone()),
        number: Some(pr.number),
        title: Some(pr.title.clone()),
        url: review.url.clone().or_else(|| Some(pr.url.clone())),
        created_at: review.submitted_at.clone(),
        updated_at: review.submitted_at.clone(),
        extra: Default::default(),
    }
}

fn commit_to_activity(repo: &str, commit: CommitDetails) -> Activity {
    Activity {
        id: commit.oid,
        kind: ActivityKind::CommitAuthored,
        repo: Some(repo.to_string()),
        number: None,
        title: commit.message_headline,
        url: commit.url,
        created_at: commit.committed_date.clone(),
        updated_at: commit.committed_date,
        extra: Default::default(),
    }
}

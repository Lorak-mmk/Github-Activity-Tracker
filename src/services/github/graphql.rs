use anyhow::{Context, Result};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::json;

const GRAPHQL_URL: &str = "https://api.github.com/graphql";

pub async fn post_graphql<T: DeserializeOwned>(
    client: &Client,
    token: &str,
    query: &str,
    variables: serde_json::Value,
) -> Result<T> {
    post_graphql_with_verbosity(client, token, query, variables, false).await
}

pub async fn post_graphql_with_verbosity<T: DeserializeOwned>(
    client: &Client,
    token: &str,
    query: &str,
    variables: serde_json::Value,
    verbose: bool,
) -> Result<T> {
    if verbose {
        eprintln!("[API] POST {}", GRAPHQL_URL);
        eprintln!("[API]   variables: {}", variables);
        // Print a summary of the query (first line or operation name)
        let query_summary = query
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("(empty query)")
            .trim();
        eprintln!("[API]   query: {}", query_summary);
    }

    let resp = client
        .post(GRAPHQL_URL)
        .bearer_auth(token)
        .json(&json!({ "query": query, "variables": variables }))
        .send()
        .await
        .context("sending graphql request")?;

    let status = resp.status();
    let body = resp.text().await.context("reading graphql body")?;
    if !status.is_success() {
        anyhow::bail!("GraphQL error {}: {}", status, body);
    }

    let parsed: serde_json::Value = serde_json::from_str(&body).context("parsing graphql json")?;
    if let Some(errors) = parsed.get("errors") {
        anyhow::bail!("GraphQL returned errors: {}", errors);
    }
    let data = parsed
        .get("data")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("GraphQL response missing data"))?;
    let typed: T = serde_json::from_value(data).context("deserializing graphql data")?;
    Ok(typed)
}

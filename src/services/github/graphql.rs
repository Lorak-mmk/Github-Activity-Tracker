use anyhow::{Context, Result};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::json;

pub async fn post_graphql<T: DeserializeOwned>(
    client: &Client,
    token: &str,
    query: &str,
    variables: serde_json::Value,
) -> Result<T> {
    let resp = client
        .post("https://api.github.com/graphql")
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

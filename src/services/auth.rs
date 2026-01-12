use anyhow::{Context, Result, bail};
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct AuthToken(pub String);

pub async fn resolve_token(cli_token: Option<String>) -> Result<AuthToken> {
    if let Some(token) = cli_token {
        return Ok(AuthToken(token));
    }
    if let Ok(token) = std::env::var("GITHUB_TOKEN")
        && !token.trim().is_empty()
    {
        return Ok(AuthToken(token));
    }
    if let Ok(token) = gh_auth_token().await {
        return Ok(AuthToken(token));
    }
    bail!("No GitHub token found. Provide --token, set GITHUB_TOKEN, or login via gh.")
}

async fn gh_auth_token() -> Result<String> {
    let output = tokio::process::Command::new("gh")
        .args(["auth", "token"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .context("running gh auth token")?;
    if !output.status.success() {
        bail!("gh auth token failed; ensure gh is installed and authenticated");
    }
    let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if token.is_empty() {
        bail!("gh returned empty token");
    }
    Ok(token)
}

use crate::config::Config;
use crate::fetch::{FetchConfig, default_week_range_local, fetch_activity};
use crate::output::OutputFormatRender;
use crate::services::auth::resolve_token;
use crate::services::github::Github;
use anyhow::Result;
use chrono::{DateTime, TimeZone, Utc};
use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use std::io::Write;

fn parse_datetime(input: Option<&str>) -> Result<Option<DateTime<Utc>>> {
    if let Some(s) = input {
        // Interpret as local time when no offset is provided
        let dt = if s.len() == 10 {
            let naive = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|e| anyhow::anyhow!("invalid date '{}': {}", s, e))?;
            let local = chrono::Local
                .from_local_datetime(
                    &naive.and_hms_opt(0, 0, 0).ok_or_else(|| {
                        anyhow::anyhow!("invalid time for date '{}': 00:00:00", s)
                    })?,
                )
                .single()
                .ok_or_else(|| anyhow::anyhow!("failed to convert date '{}' to local time", s))?;
            local.with_timezone(&Utc)
        } else {
            match DateTime::parse_from_rfc3339(s) {
                Ok(dt) => dt.with_timezone(&Utc),
                Err(_) => {
                    let naive = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S")
                        .map_err(|e| anyhow::anyhow!("invalid datetime '{}': {}", s, e))?;
                    let local = chrono::Local
                        .from_local_datetime(&naive)
                        .single()
                        .ok_or_else(|| {
                            anyhow::anyhow!("failed to convert datetime '{}' to local time", s)
                        })?;
                    local.with_timezone(&Utc)
                }
            }
        };
        Ok(Some(dt))
    } else {
        Ok(None)
    }
}

#[derive(Parser, Debug)]
#[command(name = "gas-activity", about = "Fetch GitHub activity", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// GitHub username (defaults to viewer)
    #[arg(global = true, long)]
    pub user: Option<String>,

    /// Organization filter
    #[arg(global = true, long)]
    pub org: Option<String>,

    /// Repository filter (owner/name)
    #[arg(global = true, long)]
    pub repo: Option<String>,

    /// Since datetime (ISO 8601)
    #[arg(global = true, long)]
    pub since: Option<String>,

    /// Until datetime (ISO 8601)
    #[arg(global = true, long)]
    pub until: Option<String>,

    /// Activity types
    #[arg(global = true, long, value_enum)]
    pub types: Vec<ActivityType>,

    /// Output format
    #[arg(global = true, long, value_enum)]
    pub format: Option<OutputFormat>,

    /// Output file
    #[arg(global = true, long)]
    pub out: Option<String>,

    /// Max items per stream
    #[arg(global = true, long)]
    pub max_items: Option<usize>,

    /// GitHub token
    #[arg(global = true, long)]
    pub token: Option<String>,

    /// Verbose logging
    #[arg(global = true, short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Fetch activity (default)
    Fetch,
    /// Show token identity and scopes
    Whoami,
    /// Show rate-limit status
    RateLimit,
}

#[derive(Copy, Clone, Debug, ValueEnum, Serialize, Deserialize, PartialEq, Eq)]
pub enum ActivityType {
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

#[derive(Copy, Clone, Debug, ValueEnum, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    Table,
    Json,
    Jsonl,
    Csv,
}

impl OutputFormat {
    pub fn as_render(self) -> OutputFormatRender {
        match self {
            OutputFormat::Table => OutputFormatRender::Table,
            OutputFormat::Json => OutputFormatRender::Json,
            OutputFormat::Jsonl => OutputFormatRender::Jsonl,
            OutputFormat::Csv => OutputFormatRender::Csv,
        }
    }
}

impl Cli {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }

    pub async fn execute(&self) -> Result<()> {
        let config = Config::load(self)?;
        let token = resolve_token(config.token.clone()).await?;
        let verbose = self.verbose > 0;
        let gh = Github::with_verbosity(token.0, verbose)?;

        match self.command.as_ref().unwrap_or(&Commands::Fetch) {
            Commands::Fetch => {
                let user = match config.user.clone() {
                    Some(u) => u,
                    None => gh
                        .whoami()
                        .await
                        .map(|v| v.login)
                        .unwrap_or_else(|_| "me".to_string()),
                };
                let parsed_since = parse_datetime(config.since.as_deref())?;
                let parsed_until = parse_datetime(config.until.as_deref())?;
                let (default_since, default_until) = default_week_range_local();
                let acts = fetch_activity(
                    &gh,
                    FetchConfig {
                        user: &user,
                        org: config.org.as_deref(),
                        repo: config.repo.as_deref(),
                        since: parsed_since.or(Some(default_since)),
                        until: parsed_until.or(Some(default_until)),
                        types: &config.types,
                        max_items: config.max_items,
                    },
                )
                .await?;
                let writer = std::io::stdout();
                let mut writer = std::io::BufWriter::new(writer.lock());
                crate::output::write_activities(&acts, config.format.as_render(), &mut writer)?;
            }
            Commands::Whoami => {
                let viewer = gh.whoami().await?;
                println!("authenticated as {}", viewer.login);
            }
            Commands::RateLimit => {
                let rl = gh.rate_limit().await?;
                let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
                writeln!(
                    stdout,
                    "core: {}/{} resets at {}",
                    rl.resources.core.remaining, rl.resources.core.limit, rl.resources.core.reset
                )?;
                if let Some(search) = rl.resources.search {
                    writeln!(
                        stdout,
                        "search: {}/{} resets at {}",
                        search.remaining, search.limit, search.reset
                    )?;
                }
                if let Some(graphql) = rl.resources.graphql {
                    writeln!(
                        stdout,
                        "graphql: {}/{} resets at {}",
                        graphql.remaining, graphql.limit, graphql.reset
                    )?;
                }
            }
        }
        Ok(())
    }
}

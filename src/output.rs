use crate::model::{Activity, ActivityKind};
use anyhow::Result;
use chrono::DateTime;
use csv::WriterBuilder;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufWriter, Write};
use tabled::{Table, Tabled, settings::Width};

fn terminal_width() -> Option<usize> {
    terminal_size::terminal_size().map(|(w, _)| w.0 as usize)
}

#[derive(Tabled, serde::Serialize)]
struct ActivityRow {
    kind: String,
    title: String,
    count: String,
    url: String,
    created_at: String,
    updated_at: String,
}

fn kind_label(kind: &ActivityKind) -> &'static str {
    match kind {
        ActivityKind::IssueOpened => "Issue Opened",
        ActivityKind::IssueComment => "Issue Comment",
        ActivityKind::PROpened => "PR Opened",
        ActivityKind::PRPushed => "PR Pushed",
        ActivityKind::PRReview => "PR Review",
        ActivityKind::PRComment => "PR Comment",
        ActivityKind::CommitAuthored => "Commit Authored",
        ActivityKind::CommitPushed => "Commit Pushed",
        ActivityKind::Discussion => "Discussion",
        ActivityKind::DiscussionComment => "Discussion Comment",
        ActivityKind::Star => "Star",
        ActivityKind::Fork => "Fork",
    }
}

fn to_row(kind: &ActivityKind, entries: &[Activity]) -> ActivityRow {
    let count = entries.len();
    let mut urls = Vec::new();
    for act in entries {
        if let Some(url) = &act.url {
            urls.push(url.clone());
        }
    }
    let title = entries
        .iter()
        .filter_map(|a| a.title.as_deref())
        .next()
        .unwrap_or("")
        .to_string();
    let created_at = entries
        .iter()
        .filter_map(|a| a.created_at.as_deref())
        .filter_map(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Local))
        .min()
        .map(|d| d.to_rfc3339())
        .unwrap_or_default();
    let updated_at = entries
        .iter()
        .filter_map(|a| a.updated_at.as_deref())
        .filter_map(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Local))
        .max()
        .map(|d| d.to_rfc3339())
        .unwrap_or_default();

    ActivityRow {
        kind: kind_label(kind).to_string(),
        title,
        count: count.to_string(),
        url: urls.join("\n"),
        created_at,
        updated_at,
    }
}

#[derive(Copy, Clone, Debug)]
pub enum OutputFormatRender {
    Table,
    Json,
    Jsonl,
    Csv,
}

pub fn write_activities<W: Write>(
    activities: &[Activity],
    format: OutputFormatRender,
    mut writer: W,
) -> Result<()> {
    match format {
        OutputFormatRender::Table => {
            // group by repo -> (kind, number) for collapsing reviews/comments per issue/PR
            let mut buckets: BTreeMap<String, HashMap<(ActivityKind, Option<u64>), Vec<Activity>>> =
                BTreeMap::new();

            for act in activities {
                let repo = act.repo.clone().unwrap_or_else(|| "(unknown)".to_string());
                buckets
                    .entry(repo)
                    .or_default()
                    .entry((act.kind.clone(), act.number))
                    .or_default()
                    .push(act.clone());
            }

            for (idx, (repo, kinds)) in buckets.into_iter().enumerate() {
                if idx > 0 {
                    writeln!(writer)?;
                }
                writeln!(writer, "Repo: {}", repo)?;
                let mut rows = Vec::new();
                for ((kind, _number), acts) in kinds {
                    // collapse multiple reviews/comments per PR/issue into one row
                    rows.push(to_row(&kind, &acts));
                }
                // stable ordering: by kind label then created_at
                rows.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.created_at.cmp(&b.created_at)));
                let mut table = Table::new(rows);
                table.with(Width::wrap(terminal_width().unwrap_or(120)));
                writeln!(writer, "{}", table)?;
            }
        }
        OutputFormatRender::Json => {
            let json = serde_json::to_string_pretty(activities)?;
            writeln!(writer, "{}", json)?;
        }
        OutputFormatRender::Jsonl => {
            for act in activities {
                let line = serde_json::to_string(act)?;
                writeln!(writer, "{}", line)?;
            }
        }
        OutputFormatRender::Csv => {
            let mut wtr = WriterBuilder::new().from_writer(BufWriter::new(&mut writer));
            for act in activities {
                let row = ActivityRow {
                    kind: kind_label(&act.kind).to_string(),
                    title: act.title.clone().unwrap_or_default(),
                    count: "1".to_string(),
                    url: act.url.clone().unwrap_or_default(),
                    created_at: act.created_at.clone().unwrap_or_default(),
                    updated_at: act.updated_at.clone().unwrap_or_default(),
                };
                wtr.serialize(row)?;
            }
            wtr.flush()?;
        }
    }
    Ok(())
}

# github-activity-cli

WARN: This is entirely vibe-coded. I have no idea how sourcer code looks like. Use at your own risk.

Goals:
- Fetch GitHub activity (PRs/issues/reviews/comments/commits/discussions/stars/forks) for a user, with filters.
- Auth priority: `--token` > `GITHUB_TOKEN` > `gh auth token`.
- Outputs: table, json, jsonl, csv; optional file sink.

Current skeleton:
- `src/main.rs` uses `github_activity_cli::cli::Cli`.
- `src/lib.rs` re-exports modules.
- `src/cli.rs`: CLI flags/subcommands (`fetch`, `whoami`, `rate-limit`), activity type and format enums, token flag.
- `src/config.rs`: loads config from CLI + optional `~/.config/gas/config.toml` (token included), merges defaults.
- `src/model.rs`: `Activity` struct + `ActivityKind` enum.
- `src/services/auth.rs`: token resolution (CLI/env/gh CLI fallback).
- `src/services/github`: REST client with whoami/rate-limit; GraphQL helper stub; types for rate limit/viewer.

Next implementation steps:
1) Implement fetch pipeline: per-activity stream builders, bounding concurrency, normalizing into `Activity` records.
2) Add output renderers: table (e.g., `tabled`/`cli-table`), json/jsonl, csv, file sink append.
3) Design pagination helpers and rate-limit handling wrappers; add search/GraphQL calls.
4) Add tests: unit for config merge/auth resolution; mock HTTP for GitHub; gated integration for live tokens.

Notes:
- `ActivityType` and `OutputFormat` are `Serialize/Deserialize` to support config file enums (toml parsing may need manual serde helpers later).
- Config file path: `${config_dir}/gas/config.toml`.
- Ensure `gh` binary is optional; warn gracefully if missing.
- All GitHub calls are read-only.

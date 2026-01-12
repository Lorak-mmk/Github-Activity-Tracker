use crate::cli::{ActivityType, Cli, OutputFormat};
use anyhow::{Context, Result};
use dirs::config_dir;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default)]
pub struct FileConfig {
    pub user: Option<String>,
    pub org: Option<String>,
    pub repo: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub types: Option<Vec<ActivityType>>, // requires manual serde if used
    pub format: Option<OutputFormat>,
    pub out: Option<String>,
    pub max_items: Option<usize>,
    pub token: Option<String>,
}

#[derive(Debug)]
pub struct Config {
    pub user: Option<String>,
    pub org: Option<String>,
    pub repo: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub types: Vec<ActivityType>,
    pub format: OutputFormat,
    pub out: Option<PathBuf>,
    pub max_items: Option<usize>,
    pub token: Option<String>,
}

impl Config {
    pub fn load(cli: &Cli) -> Result<Self> {
        let file_cfg = read_config_file().unwrap_or_default();

        let types = if cli.types.is_empty() {
            file_cfg.types.unwrap_or_default()
        } else {
            cli.types.clone()
        };

        let format = cli
            .format
            .unwrap_or_else(|| file_cfg.format.unwrap_or(OutputFormat::Table));

        let out = cli
            .out
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| file_cfg.out.map(PathBuf::from));

        Ok(Self {
            user: cli.user.clone().or(file_cfg.user),
            org: cli.org.clone().or(file_cfg.org),
            repo: cli.repo.clone().or(file_cfg.repo),
            since: cli.since.clone().or(file_cfg.since),
            until: cli.until.clone().or(file_cfg.until),
            types,
            format,
            out,
            max_items: cli.max_items.or(file_cfg.max_items),
            token: cli.token.clone().or(file_cfg.token),
        })
    }
}

fn read_config_file() -> Result<FileConfig> {
    let Some(dir) = config_dir() else {
        return Ok(FileConfig::default());
    };
    let path = dir.join("gas").join("config.toml");
    if !path.exists() {
        return Ok(FileConfig::default());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("reading config file at {}", path.display()))?;
    let cfg: FileConfig = toml::from_str(&content)
        .with_context(|| format!("parsing config file at {}", path.display()))?;
    Ok(cfg)
}

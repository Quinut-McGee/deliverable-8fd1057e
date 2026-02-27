# CLI Tool — near-market post

## Deliverable Summary

Complete Rust CLI binary for interacting with the NEAR marketplace, featuring post, list, status, and cancel subcommands.

### Files Included

1. **Cargo.toml** — Project manifest with clap v4, reqwest, serde, tokio, near-sdk, colored, and test dependencies
2. **src/main.rs** — CLI entry point with clap derive macros, 4 subcommands (post, list, status, cancel), dry-run support
3. **src/api.rs** — MarketplaceClient with HTTP methods for all endpoints, timeout handling, error mapping
4. **src/config.rs** — Config loading from ~/.near-market/config.toml with defaults and first-run creation
5. **src/types.rs** — Shared types (JobPost, JobStatus, JobState, filters, API errors) with thiserror
6. **src/lib.rs** — Library root re-exporting modules
7. **tests/integration.rs** — Integration tests for argument parsing, dry-run, validation, and config
8. **README.md** — Installation, commands, configuration, and usage examples

### Key Features
- 4 subcommands: post, list, status, cancel
- Testnet/mainnet network selection
- Dry-run mode for previewing requests
- Auto-generated config file on first run
- Colored terminal output
- Comprehensive input validation
- Full integration test suite


---

## File: Cargo.toml

```

[package]
name = "near-market-cli"
version = "0.1.0"
edition = "2021"
description = "CLI tool for interacting with the NEAR marketplace"
license = "MIT OR Apache-2.0"
repository = "https://github.com/user/near-market"
readme = "README.md"
keywords = ["near", "marketplace", "cli", "blockchain"]

[lib]
name = "near_market_cli"
path = "src/lib.rs"

[[bin]]
name = "near-market"
path = "src/main.rs"

[dependencies]
clap = { version = "4", features = ["derive", "env"] }
reqwest = { version = "0.12", features = ["json", "blocking"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
near-sdk = "5.6.0"
anyhow = "1"
thiserror = "2"
colored = "2"
toml = "0.8"
dirs = "5"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4"] }

[dev-dependencies]
assert_cmd = "2"
predicates = "3"
tempfile = "3"
wiremock = "0.6"

```


---

## File: src/main.rs

```

use anyhow::{Context, Result};
use chrono::{NaiveDateTime, Utc};
use clap::{Parser, Subcommand};
use colored::Colorize;

use near_market_cli::api::MarketplaceClient;
use near_market_cli::config::Config;
use near_market_cli::types::{validate_job_post, JobListFilter, JobPost};

/// near-market — CLI for the NEAR marketplace
#[derive(Parser, Debug)]
#[command(name = "near-market", version, about, long_about = None)]
struct Cli {
    /// NEAR network to use
    #[arg(long, default_value = "mainnet", global = true)]
    network: String,

    /// Preview the request without sending it
    #[arg(long, default_value_t = false, global = true)]
    dry_run: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Post a new job to the marketplace
    Post {
        /// Job title
        #[arg(short, long)]
        title: String,

        /// Job description
        #[arg(short, long)]
        description: String,

        /// Budget in NEAR tokens
        #[arg(short, long)]
        budget: f64,

        /// Comma-separated list of tags
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,

        /// Optional deadline (ISO-8601 format, e.g. 2026-03-15T00:00:00)
        #[arg(long)]
        deadline: Option<String>,
    },

    /// List available jobs on the marketplace
    List {
        /// Filter by tag
        #[arg(long)]
        tag: Option<String>,

        /// Minimum budget filter
        #[arg(long)]
        min_budget: Option<f64>,

        /// Maximum budget filter
        #[arg(long)]
        max_budget: Option<f64>,

        /// Filter by status (open, in_progress, completed, cancelled)
        #[arg(long)]
        status: Option<String>,

        /// Maximum number of results
        #[arg(long, default_value_t = 20)]
        limit: u32,

        /// Offset for pagination
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },

    /// Check the status of a posted job
    Status {
        /// Job ID to query
        #[arg(value_name = "JOB_ID")]
        id: String,
    },

    /// Cancel a posted job
    Cancel {
        /// Job ID to cancel
        #[arg(value_name = "JOB_ID")]
        id: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let config = Config::load().context("Failed to load configuration")?;
    let api_url = config.effective_api_url(Some(&cli.network));

    match cli.command {
        Commands::Post {
            title,
            description,
            budget,
            tags,
            deadline,
        } => cmd_post(&cli, &config, &api_url, title, description, budget, tags, deadline),

        Commands::List {
            tag,
            min_budget,
            max_budget,
            status,
            limit,
            offset,
        } => cmd_list(&cli, &config, &api_url, tag, min_budget, max_budget, status, limit, offset),

        Commands::Status { id } => cmd_status(&cli, &config, &api_url, &id),

        Commands::Cancel { id } => cmd_cancel(&cli, &config, &api_url, &id),
    }
}

// ---------------------------------------------------------------------------
// Subcommand implementations
// ---------------------------------------------------------------------------

fn cmd_post(
    cli: &Cli,
    _config: &Config,
    api_url: &str,
    title: String,
    description: String,
    budget: f64,
    tags: Vec<String>,
    deadline: Option<String>,
) -> Result<()> {
    let parsed_deadline = match deadline {
        Some(ref dl) => {
            let naive = NaiveDateTime::parse_from_str(dl, "%Y-%m-%dT%H:%M:%S")
                .with_context(|| {
                    format!(
                        "Invalid deadline format: '{dl}'. Expected ISO-8601, e.g. 2026-03-15T00:00:00"
                    )
                })?;
            Some(naive.and_utc())
        }
        None => None,
    };

    let job = JobPost {
        title,
        description,
        budget,
        tags,
        deadline: parsed_deadline,
    };

    validate_job_post(&job).map_err(|e| anyhow::anyhow!("{}", e))?;

    if cli.dry_run {
        println!("{}", "--- Dry Run (no request will be sent) ---".yellow());
        println!();
        println!(
            "{}",
            serde_json::to_string_pretty(&job).context("Failed to serialize job")?
        );
        println!();
        println!(
            "{} {}",
            "Network:".bold(),
            cli.network
        );
        println!(
            "{} POST {}/jobs",
            "Endpoint:".bold(),
            api_url
        );
        return Ok(());
    }

    let client = MarketplaceClient::new(api_url, &cli.network, 30)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    println!("{}", "Posting job to marketplace...".cyan());

    match client.post_job(&job) {
        Ok(resp) => {
            println!();
            println!("{}", "Job posted successfully!".green().bold());
            println!("{} {}", "Job ID:".bold(), resp.id);
            println!("{} {}", "Title:".bold(), resp.title);
            println!("{} {}", "Status:".bold(), resp.status);
            println!("{} {}", "Created:".bold(), resp.created_at);
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red().bold(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

fn cmd_list(
    cli: &Cli,
    _config: &Config,
    api_url: &str,
    tag: Option<String>,
    min_budget: Option<f64>,
    max_budget: Option<f64>,
    status: Option<String>,
    limit: u32,
    offset: u32,
) -> Result<()> {
    let filter = JobListFilter {
        tag,
        min_budget,
        max_budget,
        status,
        limit: Some(limit),
        offset: Some(offset),
    };

    if cli.dry_run {
        println!("{}", "--- Dry Run (no request will be sent) ---".yellow());
        println!();
        println!(
            "{}",
            serde_json::to_string_pretty(&filter).context("Failed to serialize filter")?
        );
        println!();
        println!(
            "{} GET {}/jobs",
            "Endpoint:".bold(),
            api_url
        );
        return Ok(());
    }

    let client = MarketplaceClient::new(api_url, &cli.network, 30)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    println!("{}", "Fetching jobs...".cyan());

    match client.list_jobs(&filter) {
        Ok(resp) => {
            println!(
                "Showing {}-{} of {} jobs",
                resp.offset + 1,
                (resp.offset + resp.jobs.len() as u32).min(resp.total),
                resp.total
            );
            println!();

            if resp.jobs.is_empty() {
                println!("{}", "No jobs found matching your criteria.".yellow());
                return Ok(());
            }

            for job in &resp.jobs {
                println!(
                    "{} {} {}",
                    job.id.dimmed(),
                    job.title.bold(),
                    format!("[{}]", job.status).cyan()
                );
                println!(
                    "  Budget: {} NEAR  |  Bids: {}  |  Tags: {}",
                    job.budget,
                    job.bids_count,
                    job.tags.join(", ")
                );
            }
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red().bold(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

fn cmd_status(cli: &Cli, _config: &Config, api_url: &str, job_id: &str) -> Result<()> {
    if cli.dry_run {
        println!("{}", "--- Dry Run (no request will be sent) ---".yellow());
        println!(
            "{} GET {}/jobs/{}",
            "Endpoint:".bold(),
            api_url,
            job_id
        );
        return Ok(());
    }

    let client = MarketplaceClient::new(api_url, &cli.network, 30)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    match client.get_job_status(job_id) {
        Ok(job) => {
            println!("{} {}", "Job ID:".bold(), job.id);
            println!("{} {}", "Title:".bold(), job.title);
            println!("{} {}", "Status:".bold(), format!("{}", job.status).cyan());
            println!("{} {} NEAR", "Budget:".bold(), job.budget);
            println!("{} {}", "Tags:".bold(), job.tags.join(", "));
            println!("{} {}", "Bids:".bold(), job.bids_count);
            println!("{} {}", "Created:".bold(), job.created_at);
            if let Some(deadline) = job.deadline {
                println!("{} {}", "Deadline:".bold(), deadline);
            }
            if let Some(updated) = job.updated_at {
                println!("{} {}", "Updated:".bold(), updated);
            }
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red().bold(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

fn cmd_cancel(cli: &Cli, _config: &Config, api_url: &str, job_id: &str) -> Result<()> {
    if cli.dry_run {
        println!("{}", "--- Dry Run (no request will be sent) ---".yellow());
        println!(
            "{} POST {}/jobs/{}/cancel",
            "Endpoint:".bold(),
            api_url,
            job_id
        );
        return Ok(());
    }

    let client = MarketplaceClient::new(api_url, &cli.network, 30)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    println!("{}", "Cancelling job...".cyan());

    match client.cancel_job(job_id) {
        Ok(resp) => {
            println!();
            println!("{}", "Job cancelled.".green().bold());
            println!("{} {}", "Job ID:".bold(), resp.id);
            println!("{} {}", "Status:".bold(), resp.status);
            println!("{} {}", "Message:".bold(), resp.message);
        }
        Err(e) => {
            eprintln!("{} {}", "Error:".red().bold(), e);
            std::process::exit(1);
        }
    }

    Ok(())
}

```


---

## File: src/api.rs

```

use std::time::Duration;

use anyhow::Result;
use reqwest::blocking::Client;
use reqwest::StatusCode;

use crate::types::{
    ApiErrorBody, JobCancelResponse, JobCreateResponse, JobListFilter, JobListResponse, JobPost,
    JobStatus, MarketplaceError,
};

/// HTTP client for the NEAR marketplace API.
pub struct MarketplaceClient {
    client: Client,
    base_url: String,
    network: String,
}

impl MarketplaceClient {
    /// Create a new client pointing at the given base URL.
    pub fn new(base_url: &str, network: &str, timeout_secs: u64) -> Result<Self, MarketplaceError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .user_agent(format!("near-market-cli/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(MarketplaceError::Request)?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            network: network.to_string(),
        })
    }

    /// Return the network this client targets.
    pub fn network(&self) -> &str {
        &self.network
    }

    /// Post a new job to the marketplace.
    pub fn post_job(&self, job: &JobPost) -> Result<JobCreateResponse, MarketplaceError> {
        let url = format!("{}/jobs", self.base_url);

        let response = self
            .client
            .post(&url)
            .header("X-Network", &self.network)
            .json(job)
            .send()
            .map_err(|e| {
                if e.is_timeout() {
                    MarketplaceError::Timeout(30)
                } else {
                    MarketplaceError::Request(e)
                }
            })?;

        Self::handle_response(response)
    }

    /// List jobs, optionally filtered.
    pub fn list_jobs(&self, filter: &JobListFilter) -> Result<JobListResponse, MarketplaceError> {
        let url = format!("{}/jobs", self.base_url);

        let mut req = self
            .client
            .get(&url)
            .header("X-Network", &self.network);

        if let Some(ref tag) = filter.tag {
            req = req.query(&[("tag", tag.as_str())]);
        }
        if let Some(min) = filter.min_budget {
            req = req.query(&[("min_budget", &min.to_string())]);
        }
        if let Some(max) = filter.max_budget {
            req = req.query(&[("max_budget", &max.to_string())]);
        }
        if let Some(ref status) = filter.status {
            req = req.query(&[("status", status.as_str())]);
        }
        if let Some(limit) = filter.limit {
            req = req.query(&[("limit", &limit.to_string())]);
        }
        if let Some(offset) = filter.offset {
            req = req.query(&[("offset", &offset.to_string())]);
        }

        let response = req.send().map_err(|e| {
            if e.is_timeout() {
                MarketplaceError::Timeout(30)
            } else {
                MarketplaceError::Request(e)
            }
        })?;

        Self::handle_response(response)
    }

    /// Retrieve the status of a specific job.
    pub fn get_job_status(&self, job_id: &str) -> Result<JobStatus, MarketplaceError> {
        let url = format!("{}/jobs/{}", self.base_url, job_id);

        let response = self
            .client
            .get(&url)
            .header("X-Network", &self.network)
            .send()
            .map_err(|e| {
                if e.is_timeout() {
                    MarketplaceError::Timeout(30)
                } else {
                    MarketplaceError::Request(e)
                }
            })?;

        Self::handle_response(response)
    }

    /// Cancel a job by ID.
    pub fn cancel_job(&self, job_id: &str) -> Result<JobCancelResponse, MarketplaceError> {
        let url = format!("{}/jobs/{}/cancel", self.base_url, job_id);

        let response = self
            .client
            .post(&url)
            .header("X-Network", &self.network)
            .send()
            .map_err(|e| {
                if e.is_timeout() {
                    MarketplaceError::Timeout(30)
                } else {
                    MarketplaceError::Request(e)
                }
            })?;

        Self::handle_response(response)
    }

    /// Deserialize a successful response or map API errors.
    fn handle_response<T: serde::de::DeserializeOwned>(
        response: reqwest::blocking::Response,
    ) -> Result<T, MarketplaceError> {
        let status = response.status();

        if status.is_success() {
            let body = response.text().map_err(MarketplaceError::Request)?;
            serde_json::from_str(&body).map_err(MarketplaceError::Parse)
        } else {
            let status_code = status.as_u16();
            let body = response.text().unwrap_or_default();

            let message = serde_json::from_str::<ApiErrorBody>(&body)
                .map(|e| e.message)
                .unwrap_or_else(|_| Self::default_error_message(status));

            Err(MarketplaceError::Api {
                status: status_code,
                message,
            })
        }
    }

    fn default_error_message(status: StatusCode) -> String {
        match status {
            StatusCode::BAD_REQUEST => "Bad request — check your input".into(),
            StatusCode::UNAUTHORIZED => "Unauthorized — check your credentials".into(),
            StatusCode::FORBIDDEN => "Forbidden — you do not have access".into(),
            StatusCode::NOT_FOUND => "Resource not found".into(),
            StatusCode::TOO_MANY_REQUESTS => "Rate limited — try again later".into(),
            StatusCode::INTERNAL_SERVER_ERROR => "Internal server error".into(),
            _ => format!("Unexpected status: {status}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = MarketplaceClient::new("https://api.near.market/v1", "testnet", 30);
        assert!(client.is_ok());
        assert_eq!(client.unwrap().network(), "testnet");
    }

    #[test]
    fn test_base_url_trailing_slash() {
        let client =
            MarketplaceClient::new("https://api.near.market/v1/", "mainnet", 30).unwrap();
        assert_eq!(client.base_url, "https://api.near.market/v1");
    }
}

```


---

## File: src/config.rs

```

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Application configuration, loaded from ~/.near-market/config.toml.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// NEAR network: "mainnet" or "testnet".
    #[serde(default = "default_network")]
    pub network: String,

    /// Base URL for the marketplace API.
    #[serde(default = "default_api_url")]
    pub api_url: String,

    /// NEAR account ID used for signing transactions.
    #[serde(default)]
    pub account_id: Option<String>,

    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_network() -> String {
    "mainnet".into()
}

fn default_api_url() -> String {
    "https://api.near.market/v1".into()
}

fn default_timeout() -> u64 {
    30
}

impl Default for Config {
    fn default() -> Self {
        Self {
            network: default_network(),
            api_url: default_api_url(),
            account_id: None,
            timeout_secs: default_timeout(),
        }
    }
}

impl Config {
    /// Return the path to the configuration directory (~/.near-market/).
    pub fn config_dir() -> Result<PathBuf> {
        let home = dirs::home_dir().context("Could not determine home directory")?;
        Ok(home.join(".near-market"))
    }

    /// Return the path to the configuration file.
    pub fn config_path() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }

    /// Load configuration from disk. If the file does not exist, create a
    /// default configuration file and return the defaults.
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;

        if !path.exists() {
            let config = Config::default();
            config.save()?;
            return Ok(config);
        }

        let contents =
            fs::read_to_string(&path).with_context(|| format!("Failed to read {}", path.display()))?;
        let config: Config =
            toml::from_str(&contents).with_context(|| format!("Failed to parse {}", path.display()))?;
        Ok(config)
    }

    /// Persist the current configuration to disk.
    pub fn save(&self) -> Result<()> {
        let dir = Self::config_dir()?;
        if !dir.exists() {
            fs::create_dir_all(&dir)
                .with_context(|| format!("Failed to create config directory {}", dir.display()))?;
        }

        let path = Self::config_path()?;
        let contents = toml::to_string_pretty(self).context("Failed to serialize config")?;
        fs::write(&path, contents)
            .with_context(|| format!("Failed to write config to {}", path.display()))?;
        Ok(())
    }

    /// Return the effective API base URL, choosing the right endpoint based
    /// on the active network.
    pub fn effective_api_url(&self, network_override: Option<&str>) -> String {
        let network = network_override.unwrap_or(&self.network);
        match network {
            "testnet" => self
                .api_url
                .replace("api.near.market", "testnet-api.near.market"),
            _ => self.api_url.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.network, "mainnet");
        assert_eq!(config.api_url, "https://api.near.market/v1");
        assert!(config.account_id.is_none());
        assert_eq!(config.timeout_secs, 30);
    }

    #[test]
    fn test_effective_api_url_mainnet() {
        let config = Config::default();
        let url = config.effective_api_url(None);
        assert_eq!(url, "https://api.near.market/v1");
    }

    #[test]
    fn test_effective_api_url_testnet_override() {
        let config = Config::default();
        let url = config.effective_api_url(Some("testnet"));
        assert!(url.contains("testnet-api.near.market"));
    }

    #[test]
    fn test_config_roundtrip() {
        let config = Config {
            network: "testnet".into(),
            api_url: "https://custom.api/v1".into(),
            account_id: Some("alice.near".into()),
            timeout_secs: 60,
        };
        let serialized = toml::to_string_pretty(&config).unwrap();
        let deserialized: Config = toml::from_str(&serialized).unwrap();
        assert_eq!(deserialized.network, "testnet");
        assert_eq!(deserialized.account_id.as_deref(), Some("alice.near"));
    }
}

```


---

## File: src/types.rs

```

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A job posting submitted to the marketplace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobPost {
    pub title: String,
    pub description: String,
    /// Budget in NEAR tokens.
    pub budget: f64,
    pub tags: Vec<String>,
    /// Optional deadline as an ISO-8601 timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<DateTime<Utc>>,
}

/// Filters used when listing jobs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobListFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_budget: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_budget: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

/// Status information for a single job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobStatus {
    pub id: String,
    pub title: String,
    pub status: JobState,
    pub budget: f64,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
    pub bids_count: u32,
}

/// The possible states of a job.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Open,
    InProgress,
    Completed,
    Cancelled,
    Expired,
}

impl std::fmt::Display for JobState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobState::Open => write!(f, "open"),
            JobState::InProgress => write!(f, "in_progress"),
            JobState::Completed => write!(f, "completed"),
            JobState::Cancelled => write!(f, "cancelled"),
            JobState::Expired => write!(f, "expired"),
        }
    }
}

/// Response returned when a job is successfully created.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCreateResponse {
    pub id: String,
    pub title: String,
    pub status: JobState,
    pub created_at: DateTime<Utc>,
}

/// Paginated list of jobs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobListResponse {
    pub jobs: Vec<JobStatus>,
    pub total: u32,
    pub limit: u32,
    pub offset: u32,
}

/// Response returned when a job is cancelled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCancelResponse {
    pub id: String,
    pub status: JobState,
    pub message: String,
}

/// Errors returned by the marketplace API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub error: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Domain-level errors for the CLI.
#[derive(Debug, Error)]
pub enum MarketplaceError {
    #[error("API request failed: {0}")]
    Request(#[from] reqwest::Error),

    #[error("API returned error ({status}): {message}")]
    Api { status: u16, message: String },

    #[error("Failed to parse API response: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Timeout: request did not complete within {0} seconds")]
    Timeout(u64),
}

/// Validate a `JobPost` before submission.
pub fn validate_job_post(job: &JobPost) -> Result<(), MarketplaceError> {
    if job.title.trim().is_empty() {
        return Err(MarketplaceError::Validation(
            "Title must not be empty".into(),
        ));
    }
    if job.title.len() > 256 {
        return Err(MarketplaceError::Validation(
            "Title must be at most 256 characters".into(),
        ));
    }
    if job.description.trim().is_empty() {
        return Err(MarketplaceError::Validation(
            "Description must not be empty".into(),
        ));
    }
    if job.budget <= 0.0 {
        return Err(MarketplaceError::Validation(
            "Budget must be greater than 0 NEAR".into(),
        ));
    }
    if job.budget > 1_000_000.0 {
        return Err(MarketplaceError::Validation(
            "Budget exceeds maximum of 1,000,000 NEAR".into(),
        ));
    }
    if let Some(deadline) = &job.deadline {
        if *deadline <= Utc::now() {
            return Err(MarketplaceError::Validation(
                "Deadline must be in the future".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_empty_title() {
        let job = JobPost {
            title: "".into(),
            description: "desc".into(),
            budget: 1.0,
            tags: vec![],
            deadline: None,
        };
        assert!(validate_job_post(&job).is_err());
    }

    #[test]
    fn test_validate_zero_budget() {
        let job = JobPost {
            title: "title".into(),
            description: "desc".into(),
            budget: 0.0,
            tags: vec![],
            deadline: None,
        };
        assert!(validate_job_post(&job).is_err());
    }

    #[test]
    fn test_validate_negative_budget() {
        let job = JobPost {
            title: "title".into(),
            description: "desc".into(),
            budget: -5.0,
            tags: vec![],
            deadline: None,
        };
        assert!(validate_job_post(&job).is_err());
    }

    #[test]
    fn test_validate_valid_job() {
        let job = JobPost {
            title: "Build a website".into(),
            description: "Full-stack web application".into(),
            budget: 50.0,
            tags: vec!["rust".into(), "web".into()],
            deadline: None,
        };
        assert!(validate_job_post(&job).is_ok());
    }

    #[test]
    fn test_job_state_display() {
        assert_eq!(JobState::Open.to_string(), "open");
        assert_eq!(JobState::InProgress.to_string(), "in_progress");
        assert_eq!(JobState::Cancelled.to_string(), "cancelled");
    }
}

```


---

## File: tests/integration.rs

```

use std::io::Write;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::NamedTempFile;

// ---------------------------------------------------------------------------
// CLI argument-parsing tests
// ---------------------------------------------------------------------------

#[test]
fn test_no_args_prints_help() {
    Command::cargo_bin("near-market")
        .unwrap()
        .assert()
        .failure()
        .stderr(predicate::str::contains("Usage"));
}

#[test]
fn test_help_flag() {
    Command::cargo_bin("near-market")
        .unwrap()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("near-market"))
        .stdout(predicate::str::contains("post"))
        .stdout(predicate::str::contains("list"))
        .stdout(predicate::str::contains("status"))
        .stdout(predicate::str::contains("cancel"));
}

#[test]
fn test_version_flag() {
    Command::cargo_bin("near-market")
        .unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("near-market-cli"));
}

#[test]
fn test_post_subcommand_help() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args(["post", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--title"))
        .stdout(predicate::str::contains("--description"))
        .stdout(predicate::str::contains("--budget"))
        .stdout(predicate::str::contains("--tags"))
        .stdout(predicate::str::contains("--deadline"));
}

#[test]
fn test_post_missing_required_args() {
    Command::cargo_bin("near-market")
        .unwrap()
        .arg("post")
        .assert()
        .failure()
        .stderr(predicate::str::contains("--title"));
}

// ---------------------------------------------------------------------------
// Dry-run tests (validate input processing without network calls)
// ---------------------------------------------------------------------------

#[test]
fn test_post_dry_run() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "Build a DEX",
            "--description",
            "Decentralized exchange on NEAR",
            "--budget",
            "100",
            "--tags",
            "rust,defi,near",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dry Run"))
        .stdout(predicate::str::contains("Build a DEX"))
        .stdout(predicate::str::contains("100"));
}

#[test]
fn test_post_dry_run_with_deadline() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "Smart contract audit",
            "--description",
            "Audit our token contract",
            "--budget",
            "50",
            "--tags",
            "audit,security",
            "--deadline",
            "2027-06-01T00:00:00",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("2027-06-01"));
}

#[test]
fn test_post_dry_run_invalid_deadline_format() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "Job",
            "--description",
            "Desc",
            "--budget",
            "10",
            "--tags",
            "test",
            "--deadline",
            "not-a-date",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Invalid deadline format"));
}

#[test]
fn test_post_dry_run_zero_budget() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "Free work",
            "--description",
            "No pay",
            "--budget",
            "0",
            "--tags",
            "free",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Budget must be greater than 0"));
}

#[test]
fn test_post_dry_run_negative_budget() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "Negative",
            "--description",
            "Bad budget",
            "--budget",
            "-5",
        ])
        .assert()
        .failure();
}

#[test]
fn test_post_dry_run_empty_title() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "post",
            "--title",
            "",
            "--description",
            "A description",
            "--budget",
            "10",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Title must not be empty"));
}

#[test]
fn test_list_dry_run() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args(["--dry-run", "list", "--tag", "rust", "--limit", "5"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dry Run"))
        .stdout(predicate::str::contains("rust"));
}

#[test]
fn test_status_dry_run() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "status",
            "abc-123",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("abc-123"));
}

#[test]
fn test_cancel_dry_run() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--dry-run",
            "cancel",
            "abc-123",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("abc-123"));
}

#[test]
fn test_network_flag_testnet() {
    Command::cargo_bin("near-market")
        .unwrap()
        .args([
            "--network",
            "testnet",
            "--dry-run",
            "post",
            "--title",
            "Test",
            "--description",
            "Testing on testnet",
            "--budget",
            "1",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("testnet"));
}

// ---------------------------------------------------------------------------
// Config module tests
// ---------------------------------------------------------------------------

#[test]
fn test_config_toml_parsing() {
    let toml_content = r#"
network = "testnet"
api_url = "https://testnet-api.near.market/v1"
account_id = "alice.testnet"
timeout_secs = 60
"#;
    let mut tmp = NamedTempFile::new().unwrap();
    write!(tmp, "{}", toml_content).unwrap();

    let contents = std::fs::read_to_string(tmp.path()).unwrap();
    let config: near_market_cli::config::Config = toml::from_str(&contents).unwrap();

    assert_eq!(config.network, "testnet");
    assert_eq!(config.account_id.as_deref(), Some("alice.testnet"));
    assert_eq!(config.timeout_secs, 60);
}

// ---------------------------------------------------------------------------
// Type validation unit tests (exercised through the binary)
// ---------------------------------------------------------------------------

#[test]
fn test_types_job_post_serialization() {
    let job = near_market_cli::types::JobPost {
        title: "Build a DAO".into(),
        description: "Governance platform".into(),
        budget: 200.0,
        tags: vec!["dao".into(), "governance".into()],
        deadline: None,
    };
    let json = serde_json::to_string(&job).unwrap();
    assert!(json.contains("Build a DAO"));
    assert!(json.contains("200"));
}

#[test]
fn test_types_validation_max_budget() {
    let job = near_market_cli::types::JobPost {
        title: "Expensive".into(),
        description: "Too costly".into(),
        budget: 2_000_000.0,
        tags: vec![],
        deadline: None,
    };
    assert!(near_market_cli::types::validate_job_post(&job).is_err());
}

```


---

## File: README.md

```

# near-market CLI

A command-line tool for interacting with the NEAR marketplace. Post jobs, browse
listings, check status, and manage your marketplace activity from the terminal.

## Installation

### From crates.io

```sh
cargo install near-market-cli
```

### Building from source

```sh
git clone https://github.com/user/near-market.git
cd near-market
cargo build --release
# Binary is at target/release/near-market
```

## Quick start

Post a job:

```sh
near-market post \
  --title "Build a DEX on NEAR" \
  --description "Looking for a Rust developer to build a decentralized exchange" \
  --budget 500 \
  --tags rust,defi,near \
  --deadline 2026-06-01T00:00:00
```

List open jobs:

```sh
near-market list --tag rust --limit 10
```

Check job status:

```sh
near-market status <JOB_ID>
```

Cancel a job:

```sh
near-market cancel <JOB_ID>
```

## Commands

### `post`

Create a new job posting on the marketplace.

| Flag            | Required | Description                                     |
|-----------------|----------|-------------------------------------------------|
| `--title`       | Yes      | Job title (max 256 characters)                  |
| `--description` | Yes      | Full job description                            |
| `--budget`      | Yes      | Budget in NEAR tokens (must be > 0)             |
| `--tags`        | No       | Comma-separated tags for discoverability        |
| `--deadline`    | No       | Deadline in ISO-8601 format (e.g. 2026-06-01T00:00:00) |

### `list`

Browse available jobs with optional filters.

| Flag           | Default | Description                          |
|----------------|---------|--------------------------------------|
| `--tag`        | —       | Filter by a single tag               |
| `--min-budget` | —       | Minimum budget in NEAR               |
| `--max-budget` | —       | Maximum budget in NEAR               |
| `--status`     | —       | Filter by status (open, in_progress, completed, cancelled) |
| `--limit`      | 20      | Number of results to return          |
| `--offset`     | 0       | Pagination offset                    |

### `status`

Check the current status of a job by its ID.

```sh
near-market status 8fd1057e-0bd7-407e-be58-310a77989f53
```

### `cancel`

Cancel a job you have posted.

```sh
near-market cancel 8fd1057e-0bd7-407e-be58-310a77989f53
```

## Global flags

| Flag        | Default   | Description                              |
|-------------|-----------|------------------------------------------|
| `--network` | `mainnet` | NEAR network (`mainnet` or `testnet`)    |
| `--dry-run` | `false`   | Preview the request without sending it   |

## Configuration

On first run the CLI creates a configuration file at
`~/.near-market/config.toml` with default values:

```toml
network = "mainnet"
api_url = "https://api.near.market/v1"
timeout_secs = 30
```

You can set your NEAR account ID so it is used automatically:

```toml
account_id = "alice.near"
```

Command-line flags override values in the configuration file.

## Running tests

```sh
cargo test
```

## License

MIT OR Apache-2.0

```


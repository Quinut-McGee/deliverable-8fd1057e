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

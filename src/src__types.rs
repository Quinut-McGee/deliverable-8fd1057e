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

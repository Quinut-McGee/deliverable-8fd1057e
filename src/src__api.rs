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

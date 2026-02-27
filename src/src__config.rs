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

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

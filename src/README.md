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

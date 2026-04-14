# Rust Log Analyzer

A blazing-fast CLI log file analyzer. Processes millions of lines in seconds using parallel I/O and Rayon.

## Features

- **Multi-file parallel processing** — analyzes multiple files simultaneously
- **Level filtering** — filter by ERROR, WARN, INFO, DEBUG
- **Keyword search** — regex-powered pattern matching (case-insensitive)
- **Summary report** — counts by level, top errors, file stats
- **Multiple output formats** — summary, raw lines, JSON
- **Export** — save results to `.json` or `.csv`
- **Tail mode** — show only the last N matching lines

## Quick Start

```bash
git clone https://github.com/zakmafia/rust-log-analyzer
cd rust-log-analyzer
cargo build --release
./target/release/loganalyzer --help
```

## Usage

```bash
# Analyze a log file, show summary
loganalyzer app.log

# Filter only errors
loganalyzer app.log --level ERROR

# Search for a keyword across multiple files
loganalyzer *.log --pattern "database" --output lines

# Show last 50 warnings, export to JSON
loganalyzer app.log --level WARN --tail 50 --export report.json

# Read from stdin
cat app.log | loganalyzer --level ERROR --output json
```

## Example Output

```
═══════ Log Analysis Report ═══════
  Files analyzed : 3
  Total lines    : 1,284,922
  Matched lines  : 3,847

─── By Level ───
       ERROR : 312
        WARN : 1,204
        INFO : 2,331

─── Top Errors ───
  1. Connection timeout to db-primary:5432
  2. Failed to parse JSON payload: unexpected token
```

## Tech Stack

- **Language**: Rust 1.70+
- **CLI**: clap 4 (derive macros)
- **Parallelism**: rayon
- **Serialization**: serde + serde_json
- **Regex**: regex crate
- **Colors**: colored

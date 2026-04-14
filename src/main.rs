use clap::{Parser, ValueEnum};
use colored::Colorize;
use rayon::prelude::*;
use regex::Regex;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead},
    path::PathBuf,
};

// ── CLI ────────────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
#[command(
    name = "loganalyzer",
    about = "⚡ Blazing-fast log file analyzer",
    version = "0.1.0"
)]
struct Cli {
    /// Log file(s) to analyze (omit to read from stdin)
    #[arg(value_name = "FILE")]
    files: Vec<PathBuf>,

    /// Filter by log level (can be repeated)
    #[arg(short, long, value_name = "LEVEL")]
    level: Vec<String>,

    /// Filter lines containing this keyword (case-insensitive)
    #[arg(short, long, value_name = "PATTERN")]
    pattern: Option<String>,

    /// Show only the last N matching lines
    #[arg(short = 'n', long, value_name = "N")]
    tail: Option<usize>,

    /// Output format
    #[arg(short, long, default_value = "summary")]
    output: OutputFormat,

    /// Export results to a file (JSON or CSV based on extension)
    #[arg(short, long, value_name = "FILE")]
    export: Option<PathBuf>,
}

#[derive(ValueEnum, Clone, Debug)]
enum OutputFormat {
    Summary,
    Lines,
    Json,
}

// ── Log parsing ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
struct LogEntry {
    line_no: usize,
    level: String,
    timestamp: Option<String>,
    message: String,
    raw: String,
}

fn detect_level(line: &str) -> String {
    let upper = line.to_uppercase();
    for lvl in &["CRITICAL", "FATAL", "ERROR", "WARN", "WARNING", "INFO", "DEBUG", "TRACE"] {
        if upper.contains(lvl) {
            return lvl.trim_matches('I').to_string(); // normalize WARNING → WARN
        }
    }
    "UNKNOWN".to_string()
}

fn parse_timestamp(line: &str) -> Option<String> {
    // Matches common formats: 2024-01-15 or 2024-01-15T10:30:00
    let re = Regex::new(r"\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2})?").unwrap();
    re.find(line).map(|m| m.as_str().to_string())
}

fn parse_line(raw: &str, line_no: usize) -> LogEntry {
    let level = detect_level(raw);
    let ts = parse_timestamp(raw);
    // Message = everything after the level keyword (heuristic)
    let message = raw
        .splitn(2, &level)
        .nth(1)
        .unwrap_or(raw)
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_string();

    LogEntry {
        line_no,
        level,
        timestamp: ts,
        message,
        raw: raw.to_string(),
    }
}

// ── Analysis ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Summary {
    total_lines: usize,
    matched_lines: usize,
    by_level: HashMap<String, usize>,
    files_analyzed: usize,
    top_errors: Vec<String>,
}

fn level_color(level: &str, text: &str) -> String {
    match level {
        "ERROR" | "CRITICAL" | "FATAL" => text.red().bold().to_string(),
        "WARN"  => text.yellow().to_string(),
        "INFO"  => text.green().to_string(),
        "DEBUG" => text.cyan().to_string(),
        _       => text.white().to_string(),
    }
}

// ── Main ───────────────────────────────────────────────────────────────────

fn collect_lines(files: &[PathBuf]) -> Vec<(usize, String)> {
    if files.is_empty() {
        // Read stdin
        let stdin = io::stdin();
        return stdin
            .lock()
            .lines()
            .enumerate()
            .filter_map(|(i, l)| l.ok().map(|s| (i + 1, s)))
            .collect();
    }

    files
        .par_iter()
        .flat_map(|path| {
            let content = fs::read_to_string(path).unwrap_or_default();
            content
                .lines()
                .enumerate()
                .map(|(i, l)| (i + 1, l.to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn main() {
    let cli = Cli::parse();

    // Filter levels to uppercase set
    let filter_levels: Vec<String> = cli.level.iter().map(|l| l.to_uppercase()).collect();

    // Keyword pattern
    let kw_re = cli.pattern.as_ref().map(|p| {
        Regex::new(&format!("(?i){}", regex::escape(p))).expect("Invalid pattern")
    });

    // Collect raw lines (parallel for multiple files)
    let raw_lines = collect_lines(&cli.files);
    let total_lines = raw_lines.len();

    // Parse + filter (parallel)
    let mut entries: Vec<LogEntry> = raw_lines
        .into_par_iter()
        .map(|(no, raw)| parse_line(&raw, no))
        .filter(|e| {
            let level_ok = filter_levels.is_empty() || filter_levels.contains(&e.level);
            let kw_ok = kw_re.as_ref().map_or(true, |re| re.is_match(&e.raw));
            level_ok && kw_ok
        })
        .collect();

    // Apply tail
    if let Some(n) = cli.tail {
        let start = entries.len().saturating_sub(n);
        entries = entries[start..].to_vec();
    }

    let files_count = if cli.files.is_empty() { 1 } else { cli.files.len() };

    match cli.output {
        OutputFormat::Lines => {
            for e in &entries {
                println!(
                    "{:>6} {} {}",
                    e.line_no.to_string().dimmed(),
                    level_color(&e.level, &format!("[{:>8}]", e.level)),
                    e.raw
                );
            }
        }

        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&entries).unwrap());
        }

        OutputFormat::Summary => {
            // Build summary
            let mut by_level: HashMap<String, usize> = HashMap::new();
            for e in &entries {
                *by_level.entry(e.level.clone()).or_insert(0) += 1;
            }

            // Top 5 unique error messages
            let mut error_msgs: Vec<&str> = entries
                .iter()
                .filter(|e| e.level == "ERROR" || e.level == "CRITICAL")
                .map(|e| e.message.as_str())
                .collect();
            error_msgs.dedup();
            let top_errors: Vec<String> = error_msgs.iter().take(5).map(|s| s.to_string()).collect();

            let summary = Summary {
                total_lines,
                matched_lines: entries.len(),
                by_level: by_level.clone(),
                files_analyzed: files_count,
                top_errors,
            };

            // Pretty print
            println!("\n{}", "═══════ Log Analysis Report ═══════".bold());
            println!("  Files analyzed : {}", summary.files_analyzed);
            println!("  Total lines    : {}", summary.total_lines);
            println!("  Matched lines  : {}", summary.matched_lines);
            println!("\n{}", "─── By Level ───".bold());
            let mut sorted: Vec<_> = by_level.iter().collect();
            sorted.sort_by(|a, b| b.1.cmp(a.1));
            for (lvl, cnt) in &sorted {
                println!("  {:>10} : {}", level_color(lvl, lvl), cnt);
            }
            if !summary.top_errors.is_empty() {
                println!("\n{}", "─── Top Errors ───".bold());
                for (i, e) in summary.top_errors.iter().enumerate() {
                    let msg = if e.len() > 100 { format!("{}…", &e[..100]) } else { e.clone() };
                    println!("  {}. {}", i + 1, msg.red());
                }
            }
            println!();

            // Export
            if let Some(export_path) = &cli.export {
                let ext = export_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let content = if ext == "csv" {
                    let mut csv = "line_no,level,timestamp,message\n".to_string();
                    for e in &entries {
                        csv.push_str(&format!(
                            "{},{},{},{}\n",
                            e.line_no,
                            e.level,
                            e.timestamp.as_deref().unwrap_or(""),
                            e.message.replace(',', ";")
                        ));
                    }
                    csv
                } else {
                    serde_json::to_string_pretty(&summary).unwrap()
                };
                fs::write(export_path, content).expect("Failed to write export file");
                println!("  {} Exported to {}", "✓".green(), export_path.display());
            }
        }
    }
}

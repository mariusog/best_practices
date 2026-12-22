//! Reads what each language's coverage run measured: Go's statement profile,
//! Vitest's line summary and `cargo llvm-cov`'s line totals.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config;

/// What one language's run covered. Go counts statements and the others
/// lines: a coarse blend, but stable from run to run, which a ratchet needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub covered: u64,
    pub total: u64,
}

pub type Parts = BTreeMap<String, Part>;

impl Part {
    /// Coverage in hundredths of a percent, rounded to the nearest.
    pub fn hundredths(self) -> u64 {
        if self.total == 0 {
            return 0;
        }
        (self.covered * 10_000 + self.total / 2) / self.total
    }
}

/// Every part's numbers together: weighted by size, not an average of the
/// percentages, so a small part cannot swing the result as hard as a large one.
pub fn blend(parts: &Parts) -> Part {
    let sum = |field: fn(&Part) -> u64| parts.values().map(field).sum();
    Part {
        covered: sum(|p| p.covered),
        total: sum(|p| p.total),
    }
}

/// Reads one kind of report; the message says what is wrong with its text.
type Reader = fn(&str) -> Result<Part, String>;

/// The parts `xtask.toml` names, from their reports under `root`.
pub fn read(root: &Path) -> Result<Parts, String> {
    let reports = config::load(root)?.coverage;
    let known: [(&str, Option<String>, &str, Reader); 3] = [
        ("go", reports.go, "go test -coverprofile", go_profile),
        ("js", reports.js, "Vitest with --coverage", vitest_summary),
        ("rust", reports.rust, "cargo llvm-cov", llvm_cov_summary),
    ];
    let mut parts = Parts::new();
    for (name, path, run, reader) in known {
        let Some(path) = path else { continue };
        let text = fs::read_to_string(root.join(&path))
            .map_err(|e| format!("no coverage report at {path} ({e}): run {run} first"))?;
        let part = reader(&text).map_err(|problem| format!("{path} {problem}"))?;
        parts.insert(name.to_string(), part);
    }
    Ok(parts)
}

/// A Go cover profile. Each line after the mode is `file.go:12.34,15.2 3 1`:
/// 3 statements in the block, hit once. Summing statements is how
/// `go tool cover` gets its own total.
pub fn go_profile(profile: &str) -> Result<Part, String> {
    let mut part = Part::default();
    for line in profile.lines().filter(|l| !l.starts_with("mode:")) {
        let mut fields = line.split_whitespace().rev();
        let (Some(hits), Some(statements)) = (fields.next(), fields.next()) else {
            continue;
        };
        let (Ok(hits), Ok(statements)) = (hits.parse::<u64>(), statements.parse::<u64>()) else {
            continue;
        };
        part.total += statements;
        part.covered += if hits > 0 { statements } else { 0 };
    }
    if part.total == 0 {
        return Err("recorded no statements: did the test run cover any package?".to_string());
    }
    Ok(part)
}

#[derive(Deserialize)]
struct Lines {
    covered: u64,
    #[serde(alias = "count")]
    total: u64,
}

#[derive(Deserialize)]
struct Totals {
    lines: Lines,
}

#[derive(Deserialize)]
struct VitestSummary {
    total: Totals,
}

/// `total.lines` of Vitest's json-summary.
pub fn vitest_summary(json: &str) -> Result<Part, String> {
    let summary: VitestSummary = serde_json::from_str(json)
        .map_err(|e| format!("has no total.lines ({e}): is it a json-summary?"))?;
    Ok(Part {
        covered: summary.total.lines.covered,
        total: summary.total.lines.total,
    })
}

#[derive(Deserialize)]
struct LlvmCov {
    data: Vec<LlvmCovExport>,
}

#[derive(Deserialize)]
struct LlvmCovExport {
    totals: Totals,
}

/// `data[0].totals.lines` of `cargo llvm-cov --json --summary-only`.
pub fn llvm_cov_summary(json: &str) -> Result<Part, String> {
    let report: LlvmCov = serde_json::from_str(json)
        .map_err(|e| format!("is not cargo llvm-cov's JSON summary: {e}"))?;
    let export = report
        .data
        .first()
        .ok_or_else(|| "holds no coverage data".to_string())?;
    Ok(Part {
        covered: export.totals.lines.covered,
        total: export.totals.lines.total,
    })
}

#[cfg(test)]
#[path = "coverage_parts_tests.rs"]
pub mod tests;

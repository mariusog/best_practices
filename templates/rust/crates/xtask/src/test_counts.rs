//! Counts the tests that passed, from each runner's machine output: JUnit
//! (nextest, pytest), `go test -json` and Vitest's JSON report.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::config;

/// What marks a JUnit test case as not passed.
const NOT_PASSED: [&str; 3] = ["<failure", "<error", "<skipped"];

/// A suite and how many of its tests passed.
pub type Counts = Vec<(&'static str, usize)>;

/// Counts a suite's passing tests from the text of its reports.
type Counter = fn(&[String]) -> Result<usize, String>;

/// The passing tests of every suite `xtask.toml` names, read from the reports
/// under `root`. A suite with no report is an error: a suite left out of the
/// run must not pass.
pub fn passing(root: &Path) -> Result<Counts, String> {
    let named = config::load(root)?.tests;
    let known: [(&'static str, Option<String>, Counter); 4] = [
        ("go", named.go, |all| Ok(go_passed(all))),
        ("js", named.js, |all| {
            all.iter().map(|j| vitest_passed(j)).sum()
        }),
        ("python", named.python, |all| Ok(junit_total(all))),
        ("rust", named.rust, |all| Ok(junit_total(all))),
    ];
    let mut counts = Counts::new();
    for (suite, pattern, counter) in known {
        let Some(pattern) = pattern else { continue };
        let texts = read_all(&reports(root, &pattern, suite)?, suite)?;
        counts.push((suite, counter(&texts)?));
    }
    Ok(counts)
}

fn junit_total(reports: &[String]) -> usize {
    reports.iter().map(|xml| junit_passed(xml)).sum()
}

/// The files `pattern` names: one file, or with a `*` in the file name every
/// file in that folder that matches, in name order.
fn reports(root: &Path, pattern: &str, suite: &str) -> Result<Vec<PathBuf>, String> {
    let path = root.join(pattern);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let Some((prefix, suffix)) = name.as_deref().and_then(|n| n.split_once('*')) else {
        return Ok(vec![path]);
    };
    let dir = path.parent().unwrap_or(root);
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("no reports for the {suite} suite in {}: {e}", dir.display()))?;
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.ends_with(suffix))
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    Ok(found)
}

fn read_all(paths: &[PathBuf], suite: &str) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Err(format!(
            "no report for the {suite} suite: run it first (cargo xtask ci runs them all)"
        ));
    }
    paths.iter().map(|path| read(path, suite)).collect()
}

fn read(path: &Path, suite: &str) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|e| format!("no report for the {suite} suite at {}: {e}", path.display()))
}

/// The test cases in a JUnit report that neither failed nor were skipped.
pub fn junit_passed(xml: &str) -> usize {
    xml.split("<testcase")
        .skip(1)
        .filter(|case| case_passed(case))
        .count()
}

/// `case` is a report from just after one `<testcase` to the next.
fn case_passed(case: &str) -> bool {
    let Some(end) = tag_end(case) else {
        return false;
    };
    if !case.starts_with([' ', '\n', '\t', '>', '/']) {
        return false;
    }
    let body = case[end..].split("</testcase>").next().unwrap_or_default();
    case[..end].ends_with('/') || !NOT_PASSED.iter().any(|mark| body.contains(mark))
}

/// Where the opening tag's `>` is; one inside a quoted attribute does not count.
fn tag_end(case: &str) -> Option<usize> {
    let mut quote = None;
    for (at, c) in case.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(at),
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if open == c => quote = None,
            _ => {}
        }
    }
    None
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GoEvent {
    action: String,
    package: Option<String>,
    test: Option<String>,
}

/// The tests and subtests that passed in any of the `go test -json` outputs.
/// One that is skipped in one run and passes in another counts once.
pub fn go_passed(outputs: &[String]) -> usize {
    let events = outputs
        .iter()
        .flat_map(|o| o.lines())
        .filter_map(|l| serde_json::from_str::<GoEvent>(l).ok());
    let passed: BTreeSet<(String, String)> = events
        .filter(|event| event.action == "pass")
        .filter_map(|event| Some((event.package?, event.test?)))
        .collect();
    passed.len()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VitestReport {
    num_passed_tests: usize,
}

/// `numPassedTests` of Vitest's JSON report.
pub fn vitest_passed(json: &str) -> Result<usize, String> {
    let report: VitestReport = serde_json::from_str(json)
        .map_err(|e| format!("the js report is not Vitest's JSON report: {e}"))?;
    Ok(report.num_passed_tests)
}

#[cfg(test)]
#[path = "test_counts_tests.rs"]
pub mod tests;

//! The test ratchet: the number of passing tests in each suite never drops.
//! Coverage does not notice a deleted or skipped test when another test still
//! touches the same lines; this does (docs/ratchets.md).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::config::CONFIG;
use crate::test_counts::{self, Counts};

/// The committed baseline: passing tests per suite.
pub const BASELINE: &str = "test_baseline.json";

type Baseline = BTreeMap<String, usize>;

/// `cargo xtask test-ratchet [update]`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let counts = test_counts::passing(root)?;
    let path = root.join(BASELINE);
    match args {
        [] => check(&load(&path)?, &counts),
        [word] if word == "update" => {
            let (baseline, summary) = raised(load(&path).unwrap_or_default(), &counts);
            save(&path, &baseline)?;
            Ok(summary)
        }
        _ => Err("usage: cargo xtask test-ratchet [update]".to_string()),
    }
}

/// Fails when a suite has fewer passing tests than its baseline, or none.
pub fn check(baseline: &Baseline, counts: &Counts) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut dropped = false;
    for (suite, passed) in counts {
        let Some(held) = baseline.get(*suite) else {
            return Err(format!(
                "{BASELINE} has no number for the {suite} suite: run cargo xtask test-ratchet update"
            ));
        };
        dropped |= passed < held;
        lines.push(format!(
            "  {suite}: {passed} passing, the baseline is {held}{}",
            note(*passed, *held)
        ));
    }
    every_recorded_suite_was_counted(baseline, counts)?;
    let report = lines.join("\n");
    if dropped {
        return Err(format!(
            "test ratchet: fewer tests pass than {BASELINE} records\n{report}\n{ADVICE}"
        ));
    }
    Ok(format!("test ratchet: no suite lost a test\n{report}"))
}

const ADVICE: &str = "A failing test is fixed, or the code is: never delete, skip or ignore one to get to green. \
If a removed feature took its tests with it, lower the number by hand and say why in the pull request.";

fn note(passed: usize, held: usize) -> &'static str {
    match passed.cmp(&held) {
        std::cmp::Ordering::Less => "  <- dropped",
        std::cmp::Ordering::Greater => "  (raise it: cargo xtask test-ratchet update)",
        std::cmp::Ordering::Equal => "",
    }
}

/// A suite the baseline records must still be counted: leaving its line out
/// of `xtask.toml` must not drop its tests from the ratchet.
fn every_recorded_suite_was_counted(baseline: &Baseline, counts: &Counts) -> Result<(), String> {
    let gone: Vec<&str> = baseline
        .keys()
        .map(String::as_str)
        .filter(|held| !counts.iter().any(|(suite, _)| suite == held))
        .collect();
    if gone.is_empty() {
        return Ok(());
    }
    Err(format!(
        "test ratchet: {BASELINE} records the {} suite, which {CONFIG} no longer counts",
        gone.join(" and ")
    ))
}

/// The baseline with every suite raised to its count where that is higher. It
/// never lowers one.
pub fn raised(mut baseline: Baseline, counts: &Counts) -> (Baseline, String) {
    let mut lines = Vec::new();
    for (suite, passed) in counts {
        let held = baseline.entry((*suite).to_string()).or_insert(0);
        if passed > held {
            lines.push(format!("  {suite}: {held} -> {passed}"));
            *held = *passed;
        } else if passed < held {
            lines.push(format!("  {suite}: stays {held}, only {passed} passed"));
        }
    }
    let summary = if lines.is_empty() {
        "  nothing to raise".to_string()
    } else {
        lines.join("\n")
    };
    (baseline, format!("test ratchet: {BASELINE}\n{summary}"))
}

fn load(path: &Path) -> Result<Baseline, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("{} is not a map of suite to count: {e}", path.display()))
}

fn save(path: &Path, baseline: &Baseline) -> Result<(), String> {
    let text = serde_json::to_string_pretty(baseline).map_err(|e| e.to_string())?;
    fs::write(path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_counts::tests::{tempdir, write_reports};

    fn baseline(pairs: &[(&str, usize)]) -> Baseline {
        pairs
            .iter()
            .map(|(suite, count)| ((*suite).to_string(), *count))
            .collect()
    }

    #[test]
    fn check_passes_at_and_above_the_baseline() {
        let report = check(
            &baseline(&[("go", 5), ("rust", 3)]),
            &vec![("go", 5), ("rust", 4)],
        )
        .unwrap();
        assert!(report.contains("go: 5 passing, the baseline is 5\n"));
        assert!(report.contains("rust: 4 passing, the baseline is 3  (raise it"));
    }

    #[test]
    fn check_fails_when_one_test_is_gone_and_names_the_suite() {
        let problem = check(
            &baseline(&[("go", 5), ("rust", 3)]),
            &vec![("go", 5), ("rust", 2)],
        )
        .unwrap_err();
        assert!(problem.contains("rust: 2 passing, the baseline is 3  <- dropped"));
        assert!(problem.contains("never delete, skip or ignore"));
        assert!(!problem.contains("go: 5 passing, the baseline is 5  <-"));
    }

    #[test]
    fn check_fails_on_a_suite_the_baseline_does_not_know() {
        let problem = check(&baseline(&[("go", 5)]), &vec![("rust", 2)]).unwrap_err();
        assert!(problem.starts_with("test_baseline.json has no number for the rust suite"));
    }

    #[test]
    fn check_fails_when_a_recorded_suite_is_no_longer_counted() {
        let problem = check(&baseline(&[("go", 5), ("rust", 3)]), &vec![("rust", 3)]).unwrap_err();
        assert_eq!(
            problem,
            "test ratchet: test_baseline.json records the go suite, which xtask.toml no longer counts"
        );
    }

    #[test]
    fn raised_lifts_higher_counts_and_never_lowers() {
        let (after, summary) = raised(
            baseline(&[("go", 5), ("rust", 3)]),
            &vec![("go", 4), ("js", 2), ("rust", 6)],
        );
        assert_eq!(after, baseline(&[("go", 5), ("js", 2), ("rust", 6)]));
        assert!(summary.contains("go: stays 5, only 4 passed") && summary.contains("rust: 3 -> 6"));
        let (same, summary) = raised(after.clone(), &vec![("go", 5)]);
        assert_eq!(same, after);
        assert!(summary.ends_with("nothing to raise"));
    }

    #[test]
    fn command_records_then_holds_the_baseline() {
        let root = tempdir("ratchet");
        write_reports(&root);
        assert!(command(&root, &[]).unwrap_err().starts_with("read "));
        command(&root, &["update".to_string()]).unwrap();
        let written = fs::read_to_string(root.join(BASELINE)).unwrap();
        assert_eq!(
            written,
            "{\n  \"go\": 2,\n  \"js\": 2,\n  \"python\": 2,\n  \"rust\": 2\n}\n"
        );
        assert!(
            command(&root, &[])
                .unwrap()
                .starts_with("test ratchet: no suite lost a test")
        );
        fs::write(
            root.join("tmp/test-results/js.json"),
            "{\"numPassedTests\":1}",
        )
        .unwrap();
        assert!(
            command(&root, &[])
                .unwrap_err()
                .contains("js: 1 passing, the baseline is 2  <- dropped")
        );
        command(&root, &["update".to_string()]).unwrap();
        assert_eq!(fs::read_to_string(root.join(BASELINE)).unwrap(), written);
    }

    #[test]
    fn command_rejects_unknown_arguments_and_a_broken_baseline() {
        let root = tempdir("ratchet-args");
        write_reports(&root);
        assert!(
            command(&root, &["lower".to_string()])
                .unwrap_err()
                .starts_with("usage:")
        );
        fs::write(root.join(BASELINE), "[]").unwrap();
        assert!(
            command(&root, &[])
                .unwrap_err()
                .contains("is not a map of suite to count")
        );
    }
}

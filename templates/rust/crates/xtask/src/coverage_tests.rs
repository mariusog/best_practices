use super::*;
use crate::coverage_parts::Part;
use crate::coverage_parts::tests::write_reports;
use crate::test_counts::tests::tempdir;

fn part(covered: u64, total: u64) -> Part {
    Part { covered, total }
}

fn parts(go: (u64, u64), rust: (u64, u64)) -> Parts {
    Parts::from([
        ("go".to_string(), part(go.0, go.1)),
        ("rust".to_string(), part(rust.0, rust.1)),
    ])
}

fn baseline(blended_pct: f64, parts: Parts) -> Baseline {
    Baseline { blended_pct, parts }
}

#[test]
fn gate_passes_at_the_baseline_and_above_it() {
    let now = parts((9600, 10_000), (9700, 10_000));
    let verdict = gate(&now, Some(&baseline(96.5, now.clone())));
    assert!(verdict.passed);
    assert_eq!(
        verdict.reason,
        "Coverage 96.5% holds the 96.5% baseline and clears the 95% floor."
    );
    assert_eq!(
        (verdict.baseline_pct, verdict.delta_pct),
        (Some(96.5), Some(0.0))
    );
    assert!(gate(&now, Some(&baseline(96.49, Parts::new()))).passed);
}

#[test]
fn gate_fails_on_a_drop_of_one_hundredth_and_names_the_part_that_fell() {
    let before = parts((9600, 10_000), (9700, 10_000));
    let now = parts((9600, 10_000), (9698, 10_000));
    let verdict = gate(&now, Some(&baseline(96.5, before)));
    assert!(!verdict.passed);
    assert_eq!(
        (verdict.blended_pct, verdict.delta_pct),
        (96.49, Some(-0.01))
    );
    assert!(
        verdict
            .reason
            .starts_with("Coverage 96.49% is below the baseline of 96.5% and no drop is allowed.")
    );
    assert!(
        verdict
            .reason
            .contains(" rust fell from 97% to 96.98%. Add tests, or lower")
    );
    assert!(!verdict.reason.contains("go fell"));
}

#[test]
fn gate_fails_under_the_floor_whatever_the_baseline() {
    let now = parts((9400, 10_000), (9500, 10_000));
    let verdict = gate(&now, Some(&baseline(90.0, Parts::new())));
    assert!(!verdict.passed);
    assert_eq!(
        verdict.reason,
        "Coverage 94.5% is below the hard floor of 95%."
    );
    assert!(!gate(&now, None).passed);
}

#[test]
fn gate_passes_without_a_baseline_when_over_the_floor() {
    let verdict = gate(&parts((96, 100), (96, 100)), None);
    assert!(verdict.passed && verdict.baseline_pct.is_none() && verdict.delta_pct.is_none());
    assert!(verdict.reason.ends_with("(no baseline on file yet)."));
}

#[test]
fn the_verdict_lists_every_part_beside_its_baseline() {
    let before = Parts::from([("go".to_string(), part(95, 100))]);
    let verdict = gate(&parts((96, 100), (97, 100)), Some(&baseline(95.0, before)));
    let lines: Vec<_> = verdict
        .parts
        .iter()
        .map(|l| (l.name.as_str(), l.pct, l.baseline_pct))
        .collect();
    assert_eq!(lines, [("go", 96.0, Some(95.0)), ("rust", 97.0, None)]);
}

#[test]
fn check_writes_the_verdict_the_job_summary_reads() {
    let root = tempdir("coverage-check");
    write_reports(&root);
    let reason = command(&root, &["check".to_string()]).unwrap();
    assert_eq!(
        reason,
        "Coverage 98.14% clears the 95% floor (no baseline on file yet)."
    );
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join(CHECK_REPORT)).unwrap()).unwrap();
    assert_eq!(report["blended_pct"], 98.14);
    assert_eq!(report["passed"], true);
    assert_eq!(report["parts"][2]["name"], "rust");
}

#[test]
fn update_raises_the_baseline_and_never_lowers_it() {
    let root = tempdir("coverage-update");
    write_reports(&root);
    fs::write(root.join(BASELINE), "{\"blended_pct\": 95.5}").unwrap();
    assert_eq!(
        command(&root, &["update".to_string()]).unwrap(),
        "coverage: baseline raised to 98.14%"
    );
    let written = fs::read_to_string(root.join(BASELINE)).unwrap();
    assert!(written.starts_with(
        "{\n  \"blended_pct\": 98.14,\n  \"parts\": {\n    \"go\": {\n      \"covered\": 8,"
    ));
    fs::write(root.join(BASELINE), "{\"blended_pct\": 99.0}").unwrap();
    assert_eq!(
        command(&root, &["update".to_string()]).unwrap(),
        "coverage: baseline unchanged, 98.14% does not beat 99%"
    );
    assert_eq!(
        fs::read_to_string(root.join(BASELINE)).unwrap(),
        "{\"blended_pct\": 99.0}"
    );
}

#[test]
fn check_fails_under_the_baseline_and_on_a_corrupt_one() {
    let root = tempdir("coverage-fail");
    write_reports(&root);
    fs::write(root.join(BASELINE), "{\"blended_pct\": 99.0}").unwrap();
    assert!(
        command(&root, &["check".to_string()])
            .unwrap_err()
            .contains("is below the baseline of 99%")
    );
    fs::write(root.join(BASELINE), "not json").unwrap();
    assert!(
        command(&root, &["check".to_string()])
            .unwrap_err()
            .contains("is not a coverage baseline")
    );
}

#[test]
fn command_rejects_other_arguments() {
    let root = tempdir("coverage-args");
    write_reports(&root);
    assert!(command(&root, &[]).unwrap_err().starts_with("usage:"));
    assert!(
        command(&root, &["check".to_string(), "x".to_string()])
            .unwrap_err()
            .starts_with("usage:")
    );
}

#[test]
fn gate_fails_when_a_recorded_part_is_no_longer_measured() {
    let before = parts((9600, 10_000), (9700, 10_000));
    let now = Parts::from([("rust".to_string(), part(9700, 10_000))]);
    let verdict = gate(&now, Some(&baseline(96.5, before)));
    assert!(!verdict.passed);
    assert_eq!(
        verdict.reason,
        "coverage_baseline.json records coverage for go, which xtask.toml no longer measures."
    );
}

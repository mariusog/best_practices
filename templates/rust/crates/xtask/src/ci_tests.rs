use std::collections::BTreeSet;
use std::fs;

use super::*;
use crate::config::tests::{SAMPLE, repository, write_config};
use crate::test_counts::tests::tempdir;

const WORKFLOW: &str = include_str!("../../../.github/workflows/ci.yml");

/// The step names of the job `wanted`, in order.
fn workflow_steps<'a>(workflow: &'a str, wanted: &str) -> Vec<&'a str> {
    let mut job = "";
    let mut steps = Vec::new();
    for line in workflow.lines() {
        let top_level = line
            .strip_prefix("  ")
            .filter(|l| !l.starts_with([' ', '#']));
        if let Some(name) = top_level.and_then(|l| l.strip_suffix(':')) {
            job = name;
        } else if let Some(step) = line
            .strip_prefix("      - name: ")
            .filter(|_| job == wanted)
        {
            steps.push(step.trim_matches('"'));
        }
    }
    steps
}

/// This repository's checks and the steps of the workflow job that runs them.
fn checks_and_workflow() -> (Checks, Vec<&'static str>) {
    let checks = repository().ci.unwrap();
    let steps = workflow_steps(WORKFLOW, &checks.job);
    (checks, steps)
}

/// The names of the workflow steps that are not checks.
fn others(checks: &Checks) -> impl Iterator<Item = &str> {
    let both = checks.skipped_locally.iter().chain(&checks.workflow_only);
    both.map(String::as_str)
}

fn sample() -> Checks {
    let config: config::Config = toml::from_str(SAMPLE).unwrap();
    config.ci.unwrap()
}

fn step(name: &str, dir: &str, command: &str) -> Step {
    Step {
        name: name.to_string(),
        dir: dir.to_string(),
        command: command.to_string(),
    }
}

#[test]
fn every_check_is_a_workflow_step_of_the_same_name() {
    let (checks, workflow) = checks_and_workflow();
    let missing: Vec<&str> = checks
        .step
        .iter()
        .map(|s| s.name.as_str())
        .filter(|n| !workflow.contains(n))
        .collect();
    assert!(
        missing.is_empty(),
        "in xtask.toml but not in ci.yml: {missing:?}"
    );
}

#[test]
fn every_workflow_step_is_a_check_or_listed_as_not_one() {
    let (checks, workflow) = checks_and_workflow();
    let known: BTreeSet<&str> = checks
        .step
        .iter()
        .map(|s| s.name.as_str())
        .chain(others(&checks))
        .collect();
    let unknown: Vec<&str> = workflow
        .into_iter()
        .filter(|n| !known.contains(n))
        .collect();
    assert!(
        unknown.is_empty(),
        "in ci.yml but not in xtask.toml: {unknown:?}"
    );
}

#[test]
fn the_lists_of_other_workflow_steps_hold_nothing_stale() {
    let (checks, workflow) = checks_and_workflow();
    let stale: Vec<&str> = others(&checks).filter(|n| !workflow.contains(n)).collect();
    assert!(stale.is_empty(), "no longer in ci.yml: {stale:?}");
}

#[test]
fn the_checks_run_in_the_workflow_s_order() {
    let (checks, workflow) = checks_and_workflow();
    let at = |name: &str| workflow.iter().position(|n| *n == name);
    let positions: Vec<_> = checks.step.iter().map(|s| at(&s.name)).collect();
    assert!(positions.is_sorted(), "{positions:?}");
}

#[test]
fn workflow_steps_reads_only_the_job_asked_for() {
    let workflow = "jobs:\n  ci:\n    steps:\n      - name: Lint\n      - name: \"Test: all\"\n  \
                    # a comment:\n  deploy:\n    steps:\n      - name: Ship\n";
    assert_eq!(workflow_steps(workflow, "ci"), ["Lint", "Test: all"]);
    assert_eq!(workflow_steps(workflow, "deploy"), ["Ship"]);
}

#[test]
fn no_check_hides_its_exit_code_behind_a_pipe() {
    let checks = repository().ci.unwrap();
    // `||` is a fallback, not a pipe.
    assert!(
        checks
            .step
            .iter()
            .all(|s| !s.command.replace("||", "").contains('|'))
    );
}

#[test]
fn list_names_every_step_in_order() {
    assert_eq!(list(&sample()), "Lint\nTest");
}

#[test]
fn run_calls_every_step_and_names_what_it_skipped() {
    let mut ran = Vec::new();
    let summary = run(&sample(), &mut |step| {
        ran.push(step.name.clone());
        Ok(())
    });
    assert_eq!(ran, ["Lint", "Test"]);
    assert_eq!(
        summary.unwrap(),
        "ci: 2 checks passed. Skipped here, run by CI:\n  End to end"
    );
}

#[test]
fn run_names_no_skipped_steps_where_there_are_none() {
    let mut checks = sample();
    checks.skipped_locally.clear();

    let summary = run(&checks, &mut |_| Ok(()));

    assert_eq!(summary.unwrap(), "ci: 2 checks passed.");
}

#[test]
fn run_stops_at_the_first_failure_with_its_name_and_code() {
    let mut ran = 0;
    let outcome = run(&sample(), &mut |_| {
        ran += 1;
        Err("exit code 2".to_string())
    });
    assert_eq!(
        outcome,
        Err("step \"Lint\" failed: exit code 2".to_string())
    );
    assert_eq!(ran, 1);
}

#[test]
fn command_rejects_unknown_arguments_and_lists() {
    let root = tempdir("ci-command");
    write_config(&root);
    assert_eq!(
        command(&root, &["--list".to_string()]),
        Ok("Lint\nTest".to_string())
    );
    assert!(
        command(&root, &["--fast".to_string()])
            .unwrap_err()
            .starts_with("usage:")
    );
    fs::write(root.join(config::CONFIG), "[coverage]\n[tests]").unwrap();
    assert_eq!(
        command(&root, &["--list".to_string()]),
        Err("xtask.toml has no [ci]".to_string())
    );
}

#[test]
fn shell_reports_the_exit_code_and_runs_in_the_step_s_folder() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(shell(root, &step("ok", "src", "test -f main.rs")), Ok(()));
    assert_eq!(
        shell(root, &step("bad", ".", "exit 3")),
        Err("exit code 3".to_string())
    );
}

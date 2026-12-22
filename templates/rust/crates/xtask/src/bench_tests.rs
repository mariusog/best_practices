use super::*;
use crate::config::tests::{repository, write_config};
use crate::test_counts::tests::tempdir;

fn counts(pairs: &[(&str, u64)]) -> Counts {
    pairs
        .iter()
        .map(|(name, count)| ((*name).to_string(), *count))
        .collect()
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

/// A shell that writes `said` to stderr, as cargo passes callgrind's on.
fn saying(said: &str) -> Command {
    let mut shell = Command::new("sh");
    shell.args(["-c", "printf '%s\\n' \"$0\" >&2", said]);
    shell
}

fn names() -> Vec<String> {
    args(&["fight", "find_path", "matrix"])
}

#[test]
fn every_benchmark_is_one_the_source_plays() {
    let Some(bench) = repository().bench else {
        return;
    };
    let played = fs::read_to_string(crate::repo_root().join(&bench.source)).unwrap();
    assert!(
        bench
            .names
            .iter()
            .all(|name| played.contains(&format!("(\"{name}\", ")))
    );
    assert_eq!(played.matches("\", ").count(), bench.names.len());
}

#[test]
fn collected_reads_callgrind_s_count_and_nothing_else() {
    let said =
        "==7== Events    : Ir\n==7== Collected : 57046443\n==7== \n==7== I   refs:      57,046,443";
    assert_eq!(collected(said), Some(57_046_443));
    assert_eq!(collected("error: bench failed"), None);
    assert_eq!(collected("==7== Collected : many"), None);
}

#[test]
fn count_runs_the_command_and_reads_its_count() {
    assert_eq!(count(&mut saying("==7== Collected : 42")), Ok(42));
}

#[test]
fn count_without_a_count_says_what_it_needs_and_what_was_printed() {
    let problem = count(&mut saying("valgrind: command not found")).unwrap_err();
    assert!(problem.starts_with("sh gave no instruction count. It needs valgrind"));
    assert!(problem.ends_with("valgrind: command not found"));
    let missing = count(&mut Command::new("no-such-program-anywhere")).unwrap_err();
    assert!(missing.starts_with("run no-such-program-anywhere: "));
}

#[test]
fn counting_plays_the_named_benchmark_through_callgrind() {
    let bench = Bench {
        package: "game".to_string(),
        target: "speed".to_string(),
        source: String::new(),
        names: Vec::new(),
    };
    let cargo = counting(Path::new("/repo"), &bench, "find_path");
    let words: Vec<_> = cargo.get_args().map(|arg| arg.to_string_lossy()).collect();
    let line = words.join(" ");
    assert_eq!(cargo.get_program(), "cargo");
    assert_eq!(cargo.get_current_dir(), Some(Path::new("/repo")));
    assert!(line.contains("--package game --bench speed "));
    assert!(line.ends_with("-- --instructions find_path"));
    assert!(words.contains(&RUNNER.into()) && RUNNER.contains("--tool=callgrind"));
}

#[test]
fn check_passes_at_the_baseline_and_inside_the_tolerance() {
    let baseline = counts(&[("fight", 1000), ("matrix", 2000)]);
    let report = check(&baseline, &counts(&[("fight", 1010), ("matrix", 2000)])).unwrap();
    assert_eq!(
        report,
        "bench: no benchmark got slower\n  fight: 1010 instructions, the baseline is 1000\n  \
         matrix: 2000 instructions, the baseline is 2000"
    );
}

#[test]
fn check_fails_past_the_tolerance_and_names_the_benchmark() {
    let baseline = counts(&[("fight", 1000), ("matrix", 2000)]);
    let problem = check(&baseline, &counts(&[("fight", 1011), ("matrix", 2000)])).unwrap_err();
    assert!(problem.starts_with("bench: a benchmark got slower than bench_baseline.json allows"));
    assert!(problem.contains("  fight: 1011 instructions, the baseline is 1000  <- slower\n"));
    assert!(problem.contains("  matrix: 2000 instructions, the baseline is 2000\n"));
    assert!(problem.ends_with(ADVICE));
}

#[test]
fn check_points_at_update_only_for_a_gain_worth_recording() {
    let baseline = counts(&[("fight", 100_000), ("matrix", 100_000)]);
    let report = check(&baseline, &counts(&[("fight", 99_900), ("matrix", 99_901)])).unwrap();
    assert!(report.contains("  fight: 99900 instructions, the baseline is 100000  (lower it: "));
    assert!(report.ends_with("  matrix: 99901 instructions, the baseline is 100000"));
}

#[test]
fn check_wants_a_number_for_every_benchmark() {
    let counted = counts(&[("fight", 5)]);
    let expected = "bench_baseline.json has no number for fight: run cargo xtask bench update";
    assert_eq!(check(&Counts::new(), &counted).unwrap_err(), expected);
    assert_eq!(
        check(&counts(&[("fight", 0)]), &counted).unwrap_err(),
        expected
    );
}

#[test]
fn lowered_takes_gains_and_new_benchmarks_and_never_raises() {
    let baseline = counts(&[("fight", 1000), ("find_path", 500), ("matrix", 2000)]);
    let counted = counts(&[
        ("fight", 900),
        ("fight_outcome", 800),
        ("find_path", 501),
        ("matrix", 2000),
    ]);
    let (after, summary) = lowered(baseline, &counted);
    assert_eq!(
        after,
        counts(&[
            ("fight", 900),
            ("fight_outcome", 800),
            ("find_path", 500),
            ("matrix", 2000)
        ])
    );
    assert_eq!(
        summary,
        "bench: bench_baseline.json\n  fight: 1000 -> 900\n  fight_outcome: new at 800\n  \
         find_path: stays 500, counted 501"
    );
}

#[test]
fn lowered_says_so_when_nothing_moves() {
    let baseline = counts(&[("fight", 1000)]);
    let (after, summary) = lowered(baseline.clone(), &baseline);
    assert_eq!(after, baseline);
    assert_eq!(summary, "bench: bench_baseline.json\n  nothing to lower");
}

#[test]
fn update_writes_the_baseline_that_check_then_holds() {
    let root = tempdir("bench-run");
    let mut steady = |_: &str| Ok(1000);
    let summary = run(&root, &args(&["update"]), &names(), &mut steady).unwrap();
    assert!(summary.contains("  matrix: new at 1000"));
    assert!(run(&root, &args(&["check"]), &names(), &mut steady).is_ok());
    let mut slow = |name: &str| Ok(if name == "find_path" { 1500 } else { 1000 });
    let problem = run(&root, &args(&["check"]), &names(), &mut slow).unwrap_err();
    assert!(problem.contains("  find_path: 1500 instructions, the baseline is 1000  <- slower"));
    let written = fs::read_to_string(root.join(BASELINE)).unwrap();
    assert!(written.starts_with("{\n  \"fight\": 1000,") && written.ends_with("}\n"));
}

#[test]
fn run_fails_on_a_missing_or_broken_baseline_a_failed_count_and_other_words() {
    let root = tempdir("bench-errors");
    let mut steady = |_: &str| Ok(1000);
    let missing = run(&root, &args(&["check"]), &names(), &mut steady).unwrap_err();
    assert!(missing.starts_with("read ") && missing.contains(BASELINE));
    fs::write(root.join(BASELINE), "[]").unwrap();
    let broken = run(&root, &args(&["check"]), &names(), &mut steady).unwrap_err();
    assert!(broken.contains("is not a map of benchmark to instructions"));
    let mut failing = |_: &str| Err("no valgrind".to_string());
    assert_eq!(
        run(&root, &args(&["update"]), &names(), &mut failing).unwrap_err(),
        "no valgrind"
    );
    assert_eq!(run(&root, &[], &names(), &mut steady).unwrap_err(), USAGE);
    assert_eq!(
        run(&root, &args(&["faster"]), &names(), &mut steady).unwrap_err(),
        USAGE
    );
}

#[test]
fn command_wants_exactly_one_word() {
    let root = tempdir("bench-command");
    write_config(&root);
    let bench = "\n[bench]\npackage = \"p\"\ntarget = \"t\"\nsource = \"s\"\nnames = [\"fight\"]\n";
    let text = fs::read_to_string(root.join(config::CONFIG)).unwrap();
    fs::write(root.join(config::CONFIG), text + bench).unwrap();
    assert_eq!(command(&root, &[]).unwrap_err(), USAGE);
    assert_eq!(
        command(&root, &args(&["check", "twice"])).unwrap_err(),
        USAGE
    );
}

#[test]
fn command_needs_a_bench_table() {
    let root = tempdir("bench-none");
    write_config(&root);
    assert_eq!(
        command(&root, &args(&["check"])).unwrap_err(),
        "xtask.toml has no [bench]"
    );
}

use std::path::PathBuf;

use super::*;
use crate::test_counts::tests::tempdir;

fn run(root: &Path, args: &[&str]) {
    let identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
    let unsigned = ["-c", "commit.gpgsign=false"];
    let all = [&identity[..], &unsigned[..], args].concat();
    assert!(git(root, &all).is_some(), "git {args:?}");
}

/// A repository with two committed files, and where its record goes.
fn repository(name: &str) -> (PathBuf, PathBuf) {
    let root = tempdir(name);
    run(&root, &["init", "--quiet"]);
    fs::write(root.join("a.rs"), "fn a() {}\n").unwrap();
    fs::write(root.join("b.rs"), "fn b() {}\n").unwrap();
    run(&root, &["add", "."]);
    run(&root, &["commit", "--quiet", "-m", "start"]);
    let record = tempdir(&format!("{name}-record")).join("times");
    (root, record)
}

fn time_of(file: &Path) -> u64 {
    let modified = fs::metadata(file).unwrap().modified().unwrap();
    modified.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// What a fresh clone does: every file gets the time `at`.
fn check_out_again(root: &Path, at: u64) {
    for name in ["a.rs", "b.rs"] {
        assert!(set_time(&root.join(name), at));
    }
}

#[test]
fn an_unchanged_file_gets_the_time_it_was_first_seen_and_a_changed_one_keeps_its_own() {
    let (root, record) = repository("times-keep");
    assert_eq!(
        keep(&root, &record, 1_000).unwrap(),
        "keep-times: 0 files as last seen, 2 new or changed"
    );
    fs::write(root.join("b.rs"), "fn b() -> u8 { 1 }\n").unwrap();
    run(&root, &["commit", "--quiet", "-am", "change b"]);
    check_out_again(&root, 5_000);

    let said = keep(&root, &record, 5_001).unwrap();

    assert_eq!(said, "keep-times: 1 files as last seen, 1 new or changed");
    assert_eq!(time_of(&root.join("a.rs")), 1_000);
    assert_eq!(time_of(&root.join("b.rs")), 5_000);
}

#[test]
fn content_that_comes_back_is_new_again() {
    let (root, record) = repository("times-back");
    keep(&root, &record, 1_000).unwrap();
    fs::write(root.join("a.rs"), "fn a() -> u8 { 1 }\n").unwrap();
    run(&root, &["commit", "--quiet", "-am", "change a"]);
    keep(&root, &record, 2_000).unwrap();
    run(&root, &["revert", "--no-edit", "HEAD"]);
    check_out_again(&root, 3_000);

    keep(&root, &record, 3_001).unwrap();

    assert_eq!(time_of(&root.join("a.rs")), 3_000);
    assert_eq!(time_of(&root.join("b.rs")), 1_000);
}

#[test]
fn a_checkout_with_changes_is_refused_and_its_times_are_left() {
    let (root, record) = repository("times-dirty");
    keep(&root, &record, 1_000).unwrap();
    check_out_again(&root, 5_000);
    fs::write(root.join("a.rs"), "fn a() -> u8 { 2 }\n").unwrap();
    let edited = time_of(&root.join("a.rs"));

    let refused = keep(&root, &record, 5_001).unwrap_err();

    assert!(refused.contains("only for a clean checkout"), "{refused}");
    assert_eq!(time_of(&root.join("a.rs")), edited);
    assert_eq!(time_of(&root.join("b.rs")), 5_000);
}

#[test]
fn a_record_that_cannot_be_read_counts_every_file_as_new() {
    let (root, record) = repository("times-broken");
    fs::write(&record, "not a record\n\n").unwrap();

    let said = keep(&root, &record, 1_000).unwrap();

    assert_eq!(said, "keep-times: 0 files as last seen, 2 new or changed");
    assert_eq!(parse(&fs::read_to_string(&record).unwrap()).len(), 2);
}

#[test]
fn command_wants_one_record_file_and_a_place_it_can_write() {
    let (root, record) = repository("times-command");
    assert!(command(&root, &[]).unwrap_err().starts_with("usage:"));
    let nowhere = record.join("under/a/file").display().to_string();
    assert!(command(&root, &[nowhere]).is_err());

    let said = command(&root, &[record.display().to_string()]).unwrap();

    assert!(said.ends_with("2 new or changed"), "{said}");
}

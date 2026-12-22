use std::path::PathBuf;

use super::*;
use crate::test_counts::tests::tempdir;

const RULES_TEXT: &str = r#"
[[numbers]]
name = "The longest function allowed"
files = "clippy.toml"
pattern = 'too-many-lines-threshold = (\d+)'
may = "fall"

[[counts]]
name = "Lint suppressions in Rust"
files = "crates/**/*.rs"
pattern = '#\[expect\('

[[lists]]
name = "The golden digests"
files = "crates/engine/tests/golden.rs"
pattern = 'DIGEST: &str = "([0-9a-f]+)"'
"#;

fn run(root: &Path, args: &[&str]) {
    let identity = [
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    assert!(
        git(root, &[&identity[..], args].concat()).is_some(),
        "git {args:?}"
    );
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// A repository with one commit: the rules and one file for each of them.
fn repository(name: &str) -> PathBuf {
    let root = tempdir(name);
    run(&root, &["init", "--quiet"]);
    write(&root, RULES, RULES_TEXT);
    write(&root, "clippy.toml", "too-many-lines-threshold = 30\n");
    write(
        &root,
        "crates/engine/src/lib.rs",
        "#[expect(dead_code, reason = \"r\")]\nfn a() {}\n",
    );
    write(
        &root,
        "crates/engine/tests/golden.rs",
        "const GO_DIGEST: &str = \"667ed767\";\n",
    );
    run(&root, &["add", "."]);
    run(&root, &["commit", "--quiet", "-m", "start"]);
    root
}

#[test]
fn an_unchanged_or_tightened_tree_passes() {
    let root = repository("guard-pass");
    assert_eq!(
        guard(&root, "HEAD", false),
        Ok("The rules are as tight as they were, or tighter.".to_string())
    );
    write(&root, "clippy.toml", "too-many-lines-threshold = 25\n");
    write(&root, "crates/engine/src/lib.rs", "fn a() {}\n");
    assert!(guard(&root, "HEAD", false).is_ok());
}

#[test]
fn every_loosened_rule_is_named_and_fails() {
    let root = repository("guard-fail");
    write(&root, "clippy.toml", "too-many-lines-threshold = 60\n");
    write(
        &root,
        "crates/engine/src/new.rs",
        "#[expect(unused, reason = \"r\")]\nfn b() {}\n",
    );
    run(&root, &["add", "crates/engine/src/new.rs"]);
    write(
        &root,
        "crates/engine/tests/golden.rs",
        "const GO_DIGEST: &str = \"00000000\";\n",
    );
    let problem = guard(&root, "HEAD", false).unwrap_err();
    assert!(problem.contains("The longest function allowed may only fall: it went from 30 to 60."));
    assert!(problem.contains("Lint suppressions in Rust may not grow: there were 1, now 2."));
    assert!(problem.contains("The golden digests may not lose an entry: 667ed767."));
    assert!(problem.ends_with("says why in it (docs/ratchets.md)."));
}

#[test]
fn the_label_lets_it_through_and_still_prints_it() {
    let root = repository("guard-waived");
    write(&root, "clippy.toml", "too-many-lines-threshold = 60\n");
    let printed = guard(&root, "HEAD", true).unwrap();
    assert!(
        printed.starts_with("The longest function allowed may only fall: it went from 30 to 60.\n")
    );
    assert!(printed.ends_with("this pull request carries the rules-change label."));
}

#[test]
fn removing_a_rule_does_not_switch_it_off_for_that_change() {
    let root = repository("guard-removed-rule");
    write(&root, RULES, "");
    write(&root, "clippy.toml", "too-many-lines-threshold = 60\n");
    assert!(
        guard(&root, "HEAD", false)
            .unwrap_err()
            .contains("may only fall")
    );
    fs::remove_file(root.join(RULES)).unwrap();
    fs::remove_file(root.join("clippy.toml")).unwrap();
    assert!(
        guard(&root, "HEAD", false)
            .unwrap_err()
            .contains("is gone from clippy.toml.")
    );
}

#[test]
fn a_base_without_rules_guards_nothing_and_an_unknown_base_is_an_error() {
    let root = tempdir("guard-no-rules");
    run(&root, &["init", "--quiet"]);
    write(&root, "clippy.toml", "too-many-lines-threshold = 30\n");
    run(&root, &["add", "."]);
    run(&root, &["commit", "--quiet", "-m", "start"]);
    write(&root, RULES, RULES_TEXT);
    write(&root, "clippy.toml", "too-many-lines-threshold = 60\n");
    assert!(
        guard(&root, "HEAD", false)
            .unwrap()
            .contains("has no config/rules.toml yet")
    );
    assert!(
        guard(&root, "no-such-branch", false)
            .unwrap_err()
            .contains("is not a commit here")
    );
}

#[test]
fn a_file_not_yet_added_counts_and_an_ignored_one_does_not() {
    let root = repository("guard-untracked");
    write(&root, ".gitignore", "target/\n");
    let suppressed = fs::read_to_string(root.join("crates/engine/src/lib.rs")).unwrap();
    write(&root, "crates/engine/target/built.rs", &suppressed);
    assert!(guard(&root, "HEAD", false).is_ok());

    write(&root, "crates/engine/src/new.rs", &suppressed);

    let report = guard(&root, "HEAD", false).unwrap_err();
    assert!(report.contains("Lint suppressions in Rust"), "{report}");
}

#[test]
fn the_base_is_the_named_commit_or_origin_s_main_and_none_without_an_origin() {
    let root = repository("guard-origin");
    assert_eq!(base(&root, None), None);
    assert_eq!(
        base(&root, Some("HEAD".to_string())),
        Some("HEAD".to_string())
    );

    run(
        &root,
        &["remote", "add", "origin", "https://example.com/x.git"],
    );

    assert_eq!(base(&root, None), Some("origin/main".to_string()));
}

#[test]
fn command_takes_no_arguments() {
    assert!(
        command(Path::new("."), &["now".to_string()])
            .unwrap_err()
            .starts_with("usage:")
    );
}

#[test]
fn this_repository_s_rules_parse_and_every_rule_finds_something() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = Rules::parse(&fs::read_to_string(root.join(RULES)).unwrap()).unwrap();
    let globs: Vec<_> = rules
        .globs()
        .into_iter()
        .map(|files| glob(files).unwrap())
        .collect();
    let now = snapshot(&root, None, &globs);
    for (files, glob) in rules.globs().into_iter().zip(&globs) {
        assert!(
            now.keys().any(|path| glob.is_match(path)),
            "no file matches {files}"
        );
    }
    assert_eq!(rules.violations(&now, &now), Ok(Vec::new()));
}

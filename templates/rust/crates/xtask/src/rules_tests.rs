use super::*;

fn snapshot(files: &[(&str, &str)]) -> Snapshot {
    files
        .iter()
        .map(|(path, text)| ((*path).to_string(), (*text).to_string()))
        .collect()
}

fn loosened(rules: &str, before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<String> {
    Rules::parse(rules)
        .unwrap()
        .violations(&snapshot(before), &snapshot(after))
        .unwrap()
}

const BASELINE: &str = r#"
[[numbers]]
name = "The coverage baseline"
files = "coverage_baseline.json"
pattern = '"blended_pct": ([\d.]+)'
may = "rise"
"#;

const LIMIT: &str = r#"
[[numbers]]
name = "The longest function allowed"
files = "clippy.toml"
pattern = 'too-many-lines-threshold = (\d+)'
may = "fall"
"#;

#[test]
fn a_number_that_may_rise_fails_when_it_falls() {
    let file = |pct: &str| format!("{{\n  \"blended_pct\": {pct},\n}}");
    let (was, lower, higher) = (file("95.67"), file("95.66"), file("96"));
    let found = loosened(
        BASELINE,
        &[("coverage_baseline.json", &was)],
        &[("coverage_baseline.json", &lower)],
    );
    assert_eq!(
        found,
        ["The coverage baseline may only rise: it went from 95.67 to 95.66."]
    );
    assert!(
        loosened(
            BASELINE,
            &[("coverage_baseline.json", &was)],
            &[("coverage_baseline.json", &higher)]
        )
        .is_empty()
    );
    assert!(
        loosened(
            BASELINE,
            &[("coverage_baseline.json", &was)],
            &[("coverage_baseline.json", &was)]
        )
        .is_empty()
    );
}

#[test]
fn a_number_that_may_fall_fails_when_it_rises() {
    let before = [("clippy.toml", "too-many-lines-threshold = 30\n")];
    let found = loosened(
        LIMIT,
        &before,
        &[("clippy.toml", "too-many-lines-threshold = 40\n")],
    );
    assert_eq!(
        found,
        ["The longest function allowed may only fall: it went from 30 to 40."]
    );
    assert!(
        loosened(
            LIMIT,
            &before,
            &[("clippy.toml", "too-many-lines-threshold = 25\n")]
        )
        .is_empty()
    );
}

#[test]
fn a_number_that_disappears_fails_and_a_new_one_passes() {
    let before = [("clippy.toml", "too-many-lines-threshold = 30\n")];
    assert_eq!(
        loosened(LIMIT, &before, &[]),
        ["The longest function allowed is gone from clippy.toml."]
    );
    assert_eq!(loosened(LIMIT, &before, &[("clippy.toml", "")]).len(), 1);
    assert!(loosened(LIMIT, &[], &before).is_empty());
}

const SUPPRESSIONS: &str = r#"
[[counts]]
name = "Lint suppressions in Rust"
files = "crates/**/*.rs"
pattern = '#!?\[(?:expect|allow)\('
"#;

#[test]
fn a_count_fails_when_it_grows_across_the_matching_files() {
    let one = "#[expect(clippy::x, reason = \"r\")]\nfn a() {}\n";
    let before = [
        ("crates/a/src/lib.rs", one),
        ("crates/b/src/deep/x.rs", one),
        ("server/x.rs", ""),
    ];
    let added = [
        ("crates/a/src/lib.rs", one),
        ("crates/b/src/deep/x.rs", one),
        ("crates/c/src/n.rs", "#![allow(dead_code)]"),
    ];
    assert_eq!(
        loosened(SUPPRESSIONS, &before, &added),
        ["Lint suppressions in Rust may not grow: there were 2, now 3."]
    );
    assert!(loosened(SUPPRESSIONS, &before, &before[..1]).is_empty());
    let elsewhere = [
        ("crates/a/src/lib.rs", one),
        ("crates/b/src/deep/x.rs", one),
        ("server/x.rs", one),
    ];
    assert!(loosened(SUPPRESSIONS, &before, &elsewhere).is_empty());
}

#[test]
fn a_count_with_each_counts_inside_every_match() {
    let rules = "[[counts]]\nname = \"Files ESLint leaves out\"\nfiles = \"eslint.config.js\"\npattern = 'ignores: \\[[^\\]]*\\]'\neach = \"'[^']+'\"\n";
    let before = [(
        "eslint.config.js",
        "ignores: ['build/', 'coverage/'], other: ['x']",
    )];
    let after = [(
        "eslint.config.js",
        "ignores: ['build/', 'coverage/', 'src/'], other: []",
    )];
    assert_eq!(
        loosened(rules, &before, &after),
        ["Files ESLint leaves out may not grow: there were 2, now 3."]
    );
    assert!(loosened(rules, &after, &before).is_empty());
}

const STEPS: &str = r#"
[[lists]]
name = "The steps of the CI workflow"
files = ".github/workflows/ci.yml"
pattern = '- name: "?([^"\n]+)"?'
"#;

#[test]
fn a_list_fails_when_an_entry_disappears_or_is_renamed() {
    let before = [(
        ".github/workflows/ci.yml",
        "      - name: Lint Rust\n      - name: \"Test Rust\"\n",
    )];
    let renamed = [(
        ".github/workflows/ci.yml",
        "      - name: Lint\n      - name: Test Rust\n      - name: New\n",
    )];
    assert_eq!(
        loosened(STEPS, &before, &renamed),
        ["The steps of the CI workflow may not lose an entry: Lint Rust."]
    );
    let grown = [(
        ".github/workflows/ci.yml",
        "      - name: Test Rust\n      - name: Lint Rust\n      - name: New\n",
    )];
    assert!(loosened(STEPS, &before, &grown).is_empty());
}

#[test]
fn a_list_names_five_lost_entries_and_shortens_long_ones() {
    let rules =
        "[[lists]]\nname = \"The fixtures\"\nfiles = \"fixtures/*\"\npattern = '(?m)^(.+)$'\n";
    let long = "x".repeat(100);
    let before = format!("a\nb\nc\nd\ne\nf\ng\n{long}\n");
    let found = loosened(
        rules,
        &[("fixtures/report.md", &before)],
        &[("fixtures/report.md", "a\n")],
    );
    assert_eq!(
        found,
        ["The fixtures may not lose an entry: b, c, d, e, f and 2 more."]
    );
    let found = loosened(rules, &[("fixtures/report.md", &long)], &[]);
    assert_eq!(
        found,
        [format!(
            "The fixtures may not lose an entry: {}....",
            "x".repeat(80)
        )]
    );
}

#[test]
fn the_rules_file_is_parsed_strictly() {
    let rules = Rules::parse(&format!("{BASELINE}{SUPPRESSIONS}{STEPS}")).unwrap();
    let globs = [
        "coverage_baseline.json",
        "crates/**/*.rs",
        ".github/workflows/ci.yml",
    ];
    assert_eq!(rules.globs(), globs);
    let missing = Rules::parse("[[numbers]]\nname = \"x\"\n").unwrap_err();
    assert!(missing.starts_with("config/rules.toml: "));
    let unknown = "[[numbers]]\nname = \"x\"\nfiles = \"f\"\npattern = \"p\"\nmight = \"rise\"\n";
    assert!(Rules::parse(unknown).is_err());
}

fn error(rules: &str) -> String {
    let rules = Rules::parse(rules).unwrap();
    rules
        .violations(&Snapshot::new(), &Snapshot::new())
        .unwrap_err()
}

#[test]
fn a_broken_rule_is_an_error_and_not_a_pass() {
    let bad_pattern = error("[[counts]]\nname = \"x\"\nfiles = \"f\"\npattern = '('\n");
    assert!(bad_pattern.starts_with("rule \"x\": "));
    let no_direction = error("[[numbers]]\nname = \"x\"\nfiles = \"f\"\npattern = '(1)'\n");
    assert!(no_direction.contains("a number needs may"));
}

#[test]
fn glob_matches_as_a_shell_would() {
    let matches = |pattern: &str, path: &str| glob(pattern).unwrap().is_match(path);
    assert!(
        matches("clippy.toml", "clippy.toml")
            && !matches("clippy.toml", "crates/engine/clippy.toml")
    );
    assert!(matches(
        ".github/workflows/*.yml",
        ".github/workflows/ci.yml"
    ));
    assert!(!matches(
        ".github/workflows/*.yml",
        ".github/workflows/sub/ci.yml"
    ));
    assert!(
        matches("crates/**/*.rs", "crates/xtask/src/main.rs")
            && matches("crates/**/*.rs", "crates/a.rs")
    );
    assert!(
        !matches("crates/**/*.rs", "server/crates/a.go")
            && !matches("crates/*.rs", "crates/x/a.rs")
    );
    assert!(matches(
        "client/src/**/*.{ts,svelte}",
        "client/src/lib/a.svelte"
    ));
    assert!(!matches(
        "client/src/**/*.{ts,svelte}",
        "client/src/lib/a.tsx"
    ));
    assert!(
        matches("a?c.txt", "abc.txt") && !matches("a?c.txt", "a/c.txt") && !matches("a.c", "abc")
    );
}

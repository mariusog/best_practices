use super::*;
use crate::config::CONFIG;
use crate::config::tests::write_config;

const GO_REPORT: &str = "server/coverage.out";
const JS_REPORT: &str = "client/coverage/coverage-summary.json";
const RUST_REPORT: &str = "tmp/coverage_rust.json";

pub const GO: &str =
    "mode: atomic\na.go:1.1,2.2 3 1\na.go:3.1,4.2 2 0\nb.go:1.1,2.2 5 7\n\nnot a block\n";
pub const JS: &str = r#"{"total":{"lines":{"total":20,"covered":19,"pct":95},"statements":{"total":1,"covered":1}}}"#;
pub const RUST: &str =
    r#"{"data":[{"totals":{"lines":{"count":400,"covered":395,"percent":98.75}}}],"type":"llvm"}"#;

/// The three reports above, written where `read` looks.
pub fn write_reports(root: &Path) {
    write_config(root);
    for (path, text) in [(GO_REPORT, GO), (JS_REPORT, JS), (RUST_REPORT, RUST)] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

#[test]
fn go_profile_sums_statements_and_counts_hit_blocks() {
    assert_eq!(
        go_profile(GO),
        Ok(Part {
            covered: 8,
            total: 10
        })
    );
    assert!(
        go_profile("mode: set\n")
            .unwrap_err()
            .contains("recorded no statements")
    );
}

#[test]
fn vitest_summary_reads_total_lines() {
    assert_eq!(
        vitest_summary(JS),
        Ok(Part {
            covered: 19,
            total: 20
        })
    );
    assert!(
        vitest_summary("{\"total\":{}}")
            .unwrap_err()
            .contains("has no total.lines")
    );
}

#[test]
fn llvm_cov_summary_reads_the_line_totals() {
    assert_eq!(
        llvm_cov_summary(RUST),
        Ok(Part {
            covered: 395,
            total: 400
        })
    );
    assert!(
        llvm_cov_summary("{\"data\":[]}")
            .unwrap_err()
            .contains("holds no coverage data")
    );
    assert!(
        llvm_cov_summary("[]")
            .unwrap_err()
            .contains("is not cargo llvm-cov's JSON summary")
    );
}

#[test]
fn hundredths_rounds_to_the_nearest_and_survives_an_empty_part() {
    assert_eq!(
        Part {
            covered: 9567,
            total: 10_000
        }
        .hundredths(),
        9567
    );
    assert_eq!(
        Part {
            covered: 2,
            total: 3
        }
        .hundredths(),
        6667
    );
    assert_eq!(
        Part {
            covered: 1,
            total: 3
        }
        .hundredths(),
        3333
    );
    assert_eq!(Part::default().hundredths(), 0);
}

#[test]
fn blend_weights_each_part_by_its_size() {
    let parts = Parts::from([
        (
            "big".to_string(),
            Part {
                covered: 900,
                total: 1000,
            },
        ),
        (
            "small".to_string(),
            Part {
                covered: 10,
                total: 10,
            },
        ),
    ]);
    assert_eq!(
        blend(&parts),
        Part {
            covered: 910,
            total: 1010
        }
    );
    assert_eq!(blend(&parts).hundredths(), 9010);
}

#[test]
fn read_finds_the_three_parts_and_names_a_missing_report() {
    let root = crate::test_counts::tests::tempdir("coverage-parts");
    write_config(&root);
    assert!(
        read(&root)
            .unwrap_err()
            .starts_with("no coverage report at server/coverage.out")
    );
    write_reports(&root);
    let parts = read(&root).unwrap();
    assert_eq!(parts.keys().collect::<Vec<_>>(), ["go", "js", "rust"]);
    assert_eq!(
        parts["rust"],
        Part {
            covered: 395,
            total: 400
        }
    );
    fs::remove_file(root.join(RUST_REPORT)).unwrap();
    assert!(
        read(&root)
            .unwrap_err()
            .contains("run cargo llvm-cov first")
    );
}

#[test]
fn read_leaves_out_a_language_the_config_does_not_name() {
    let root = crate::test_counts::tests::tempdir("coverage-one-part");
    write_reports(&root);
    fs::write(
        root.join(CONFIG),
        "[coverage]\nrust = \"tmp/coverage_rust.json\"\n[tests]",
    )
    .unwrap();
    let parts = read(&root).unwrap();
    assert_eq!(parts.keys().collect::<Vec<_>>(), ["rust"]);
    fs::write(root.join(RUST_REPORT), "{\"data\":[]}").unwrap();
    assert_eq!(
        read(&root).unwrap_err(),
        "tmp/coverage_rust.json holds no coverage data"
    );
}

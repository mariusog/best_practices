use super::*;
use crate::config::CONFIG;
use crate::config::tests::write_config;

const REPORT_DIR: &str = "tmp/test-results";
const RUST_REPORT: &str = "target/nextest/ci/junit.xml";

const JUNIT: &str = r#"<?xml version="1.0"?>
<testsuites name="run" tests="5">
  <testsuite name="a" tests="5">
    <testcase name="plain" classname="a" time="0.01"/>
    <testcase name="with_output" classname="a"><system-out>fine</system-out></testcase>
    <testcase name="quoted" classname="a > b" time="0.01"/>
    <testcase name="failed" classname="a"><failure message="boom">left != right</failure></testcase>
    <testcase name="errored" classname="a"><error type="E"/></testcase>
    <testcase name="skipped" classname="a"><skipped message="needs bpy"/></testcase>
    <testcase name="flaky" classname="a"><flakyFailure/></testcase>
  </testsuite>
</testsuites>"#;

#[test]
fn junit_counts_only_cases_that_passed() {
    assert_eq!(junit_passed(JUNIT), 4);
}

#[test]
fn junit_with_no_cases_or_a_cut_off_case_counts_none() {
    assert_eq!(junit_passed("<testsuites/>"), 0);
    assert_eq!(junit_passed("<testcase name=\"cut"), 0);
    assert_eq!(junit_passed("<testcases><x/></testcases>"), 0);
}

fn event(action: &str, package: &str, test: &str) -> String {
    format!("{{\"Action\":\"{action}\",\"Package\":\"{package}\",\"Test\":\"{test}\"}}")
}

#[test]
fn go_counts_passed_tests_and_subtests_once_across_runs() {
    let race = [
        event("run", "p", "TestA"),
        event("pass", "p", "TestA"),
        event("pass", "p", "TestA/sub"),
        event("skip", "p", "TestSim"),
        event("fail", "p", "TestB"),
        "{\"Action\":\"pass\",\"Package\":\"p\"}".to_string(),
        "not json: build output".to_string(),
    ];
    let sim = [
        event("pass", "p", "TestSim"),
        event("pass", "p", "TestA"),
        event("pass", "q", "TestA"),
    ];
    assert_eq!(go_passed(&[race.join("\n"), sim.join("\n")]), 4);
    assert_eq!(go_passed(&[]), 0);
}

#[test]
fn vitest_reads_the_passed_count() {
    let report = r#"{"numTotalTests":9,"numPassedTests":7,"numPendingTests":2,"testResults":[]}"#;
    assert_eq!(vitest_passed(report), Ok(7));
    assert!(
        vitest_passed("{}")
            .unwrap_err()
            .starts_with("the js report is not Vitest's JSON report")
    );
}

/// A folder of reports where every suite has two passing tests.
pub fn write_reports(root: &Path) {
    write_config(root);
    let dir = root.join(REPORT_DIR);
    let junit = "<testsuite><testcase name=\"a\"/><testcase name=\"b\"/></testsuite>";
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(root.join("target/nextest/ci")).unwrap();
    fs::write(root.join(RUST_REPORT), junit).unwrap();
    fs::write(
        dir.join("go-race.json"),
        [event("pass", "p", "TestA"), event("skip", "p", "TestB")].join("\n"),
    )
    .unwrap();
    fs::write(dir.join("go-sim.json"), event("pass", "p", "TestB")).unwrap();
    fs::write(dir.join("js.json"), "{\"numPassedTests\":2}").unwrap();
    fs::write(dir.join("python-minis.xml"), "<testcase name=\"a\"/>").unwrap();
    fs::write(
        dir.join("python-textures.xml"),
        "<testcase name=\"b\"/><testcase name=\"c\"><skipped/></testcase>",
    )
    .unwrap();
}

#[test]
fn passing_reads_every_suite_s_reports() {
    let root = tempdir("passing");
    write_reports(&root);
    assert_eq!(
        passing(&root),
        Ok(vec![("go", 2), ("js", 2), ("python", 2), ("rust", 2)])
    );
}

#[test]
fn passing_refuses_a_suite_with_no_report() {
    let root = tempdir("missing");
    write_config(&root);
    assert!(
        passing(&root)
            .unwrap_err()
            .starts_with("no reports for the go suite in ")
    );
    write_reports(&root);
    fs::remove_file(root.join(REPORT_DIR).join("python-minis.xml")).unwrap();
    fs::remove_file(root.join(REPORT_DIR).join("python-textures.xml")).unwrap();
    assert!(
        passing(&root)
            .unwrap_err()
            .starts_with("no report for the python suite: run it first")
    );
    write_reports(&root);
    fs::remove_file(root.join(RUST_REPORT)).unwrap();
    assert!(
        passing(&root)
            .unwrap_err()
            .starts_with("no report for the rust suite at ")
    );
}

#[test]
fn passing_counts_only_the_suites_the_config_names() {
    let root = tempdir("one-suite");
    write_reports(&root);
    fs::write(
        root.join(CONFIG),
        "[coverage]\n[tests]\nrust = \"target/nextest/ci/junit.xml\"",
    )
    .unwrap();
    assert_eq!(passing(&root), Ok(vec![("rust", 2)]));
}

/// An empty folder of this test's own under the system's temporary folder.
pub fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

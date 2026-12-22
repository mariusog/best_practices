//! `xtask.toml`: what differs from one repository to the next, so the code
//! here names no repository.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

/// The file, at the repository root.
pub const CONFIG: &str = "xtask.toml";

/// One report path per language. A language the repository has not is left out.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reports {
    pub go: Option<String>,
    pub js: Option<String>,
    pub python: Option<String>,
    pub rust: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Coverage reports. Python's coverage is not measured.
    pub coverage: Reports,
    /// Test reports.
    pub tests: Reports,
    /// The required checks.
    pub ci: Option<Checks>,
    /// The performance ratchet's benchmarks, where there are any.
    pub bench: Option<Bench>,
    /// What the tests of this crate hold about the repository's Rust setup.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
    #[serde(default)]
    pub rust: RustSetup,
}

/// `[ci]`: the checks and the other steps of the workflow job that runs them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    /// The workflow job that holds the checks.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
    pub job: String,
    /// The checks, in the order they run.
    pub step: Vec<Step>,
    /// Workflow steps only CI can run.
    pub skipped_locally: Vec<String>,
    /// Workflow steps that are not checks.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
    pub workflow_only: Vec<String>,
}

/// One required check: the name it has in the workflow, the folder it runs
/// in, and its shell command.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub name: String,
    #[serde(default = "root_dir")]
    pub dir: String,
    pub command: String,
}

fn root_dir() -> String {
    ".".to_string()
}

/// `[bench]`: what plays the benchmarks and what they are called.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub package: String,
    pub target: String,
    /// The file that names the benchmarks.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
    pub source: String,
    pub names: Vec<String>,
}

/// `[rust]`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
pub struct RustSetup {
    /// The crates whose rules must replay from a seed.
    #[serde(default)]
    pub deterministic_crates: Vec<String>,
    /// The Dockerfile line that uses the pinned toolchain.
    pub image_stage: Option<String>,
    /// A package, and the crates that must never depend on it.
    #[serde(default)]
    pub forbidden_dependencies: BTreeMap<String, Vec<String>>,
}

/// `xtask.toml` under `root`.
pub fn load(root: &Path) -> Result<Config, String> {
    let text = fs::read_to_string(root.join(CONFIG)).map_err(|e| format!("read {CONFIG}: {e}"))?;
    let config: Config =
        toml::from_str(&text).map_err(|e| format!("{CONFIG} is not xtask's config: {e}"))?;
    if config.coverage.python.is_some() {
        return Err(format!("{CONFIG}: python coverage is not measured"));
    }
    if config.ci.as_ref().is_some_and(|c| c.step.is_empty()) {
        return Err(format!("{CONFIG}: [ci] has no step, so nothing is checked"));
    }
    if config.bench.as_ref().is_some_and(|b| b.names.is_empty()) {
        return Err(format!("{CONFIG}: [bench] names no benchmark"));
    }
    Ok(config)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::test_counts::tests::tempdir;

    /// A repository's file with sample paths, for tests to write and read.
    pub const SAMPLE: &str = r#"
[coverage]
go = "server/coverage.out"
js = "client/coverage/coverage-summary.json"
rust = "tmp/coverage_rust.json"

[tests]
go = "tmp/test-results/go*.json"
js = "tmp/test-results/js.json"
python = "tmp/test-results/python*.xml"
rust = "target/nextest/ci/junit.xml"

[ci]
job = "checks"
skipped_locally = ["End to end"]
workflow_only = ["Set up"]

[[ci.step]]
name = "Lint"
command = "true"

[[ci.step]]
name = "Test"
dir = "app"
command = "true"
"#;

    /// [`SAMPLE`], written under `root`.
    pub fn write_config(root: &Path) {
        fs::write(root.join(CONFIG), SAMPLE).unwrap();
    }

    /// The file of the repository this crate is in.
    pub fn repository() -> Config {
        load(&crate::repo_root()).unwrap()
    }

    #[test]
    fn load_reads_paths_checks_and_their_folders() {
        let root = tempdir("config");
        write_config(&root);
        let config = load(&root).unwrap();
        assert_eq!(config.coverage.go.as_deref(), Some("server/coverage.out"));
        let ci = config.ci.unwrap();
        assert_eq!(ci.step[0].dir, ".");
        assert_eq!(ci.step[1].dir, "app");
        assert!(config.bench.is_none() && config.rust.image_stage.is_none());
    }

    #[test]
    fn load_refuses_a_missing_or_wrong_file() {
        let root = tempdir("config-bad");
        assert!(load(&root).unwrap_err().starts_with("read xtask.toml: "));
        let ruby = SAMPLE.replace("[tests]", "[tests]\nruby = \"x\"");
        for text in ["[coverage]", &ruby, &format!("{SAMPLE}\n[more]")] {
            fs::write(root.join(CONFIG), text).unwrap();
            let problem = load(&root).unwrap_err();
            assert!(
                problem.starts_with("xtask.toml is not xtask's config"),
                "{text}"
            );
        }
    }

    #[test]
    fn load_refuses_what_would_check_nothing() {
        let root = tempdir("config-empty");
        let no_steps = format!(
            "{}step = []",
            &SAMPLE[..SAMPLE.find("[[ci.step]]").unwrap()]
        );
        let no_names = format!(
            "{SAMPLE}\n[bench]\npackage = \"p\"\ntarget = \"t\"\nsource = \"s\"\nnames = []"
        );
        let python = SAMPLE.replace("[coverage]", "[coverage]\npython = \"c\"");
        for (text, why) in [
            (no_steps, "[ci] has no step, so nothing is checked"),
            (no_names, "[bench] names no benchmark"),
            (python, "python coverage is not measured"),
        ] {
            fs::write(root.join(CONFIG), text).unwrap();
            assert!(load(&root).unwrap_err().ends_with(why), "{why}");
        }
    }
}

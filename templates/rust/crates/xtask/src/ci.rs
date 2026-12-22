//! The one list of required checks, `[ci]` in `xtask.toml`. `cargo xtask ci`
//! (and `bin/ci`) runs it locally; `.github/workflows/ci.yml` runs the same
//! checks as steps of the same names, and a test here fails when the two lists
//! drift apart.

use std::path::Path;
use std::process::Command;

use crate::config::{self, Checks, Step};

/// `cargo xtask ci [--list]`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let checks = || {
        let ci = config::load(root)?.ci;
        ci.ok_or_else(|| format!("{} has no [ci]", config::CONFIG))
    };
    match args {
        [] => run(&checks()?, &mut |step| shell(root, step)),
        [flag] if flag == "--list" => Ok(list(&checks()?)),
        _ => Err("usage: cargo xtask ci [--list]".to_string()),
    }
}

/// The step names, one a line, in the order they run.
pub fn list(checks: &Checks) -> String {
    let names: Vec<&str> = checks.step.iter().map(|s| s.name.as_str()).collect();
    names.join("\n")
}

/// Runs every step in order with `runner` and stops at the first that fails.
pub fn run(
    checks: &Checks,
    runner: &mut dyn FnMut(&Step) -> Result<(), String>,
) -> Result<String, String> {
    for step in &checks.step {
        runner(step).map_err(|why| format!("step {:?} failed: {why}", step.name))?;
    }
    let passed = format!("ci: {} checks passed.", checks.step.len());
    if checks.skipped_locally.is_empty() {
        return Ok(passed);
    }
    let skipped = checks.skipped_locally.join("\n  ");
    Ok(format!("{passed} Skipped here, run by CI:\n  {skipped}"))
}

/// Runs a step's command in its folder, with its output going straight to the terminal.
fn shell(root: &Path, step: &Step) -> Result<(), String> {
    crate::say(&format!("\n== {}\n$ {}", step.name, step.command));
    let status = Command::new("sh")
        .arg("-c")
        .arg(&step.command)
        .current_dir(root.join(&step.dir))
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.code().map_or("killed by a signal".to_string(), |c| {
            format!("exit code {c}")
        })),
        Err(e) => Err(format!("cannot start sh: {e}")),
    }
}

#[cfg(test)]
#[path = "ci_tests.rs"]
mod tests;

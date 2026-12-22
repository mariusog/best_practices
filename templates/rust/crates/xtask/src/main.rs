//! The repository's own tooling, run as `cargo xtask <command>`.

mod bench;
mod ci;
mod config;
mod coverage;
mod coverage_parts;
mod limits;
#[cfg(test)]
mod lint_config_tests;
mod rules;
mod rules_guard;
mod test_counts;
mod test_ratchet;
mod times;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// A command `cargo xtask` knows: its name, what it does, and the function
/// that does it and returns what to print.
struct Command {
    name: &'static str,
    about: &'static str,
    run: fn(&[String]) -> Result<String, String>,
}

const COMMANDS: [Command; 8] = [
    Command {
        name: "help",
        about: "List the commands",
        run: |_| Ok(usage()),
    },
    Command {
        name: "bench",
        about: "check: fail when a benchmark counts more instructions than bench_baseline.json; update: lower it",
        run: |args| bench::command(&repo_root(), args),
    },
    Command {
        name: "ci",
        about: "Run every required check, as CI does; --list prints their names",
        run: |args| ci::command(&repo_root(), args),
    },
    Command {
        name: "coverage",
        about: "check: fail when blended coverage dropped or is under 95%; update: raise the baseline",
        run: |args| coverage::command(&repo_root(), args),
    },
    Command {
        name: "keep-times",
        about: "After a fresh checkout, give unchanged files the times a record file last saw, so cargo rebuilds less",
        run: |args| times::command(&repo_root(), args),
    },
    Command {
        name: "limits",
        about: "Fail on a .rs file over 300 lines or an impl, trait or module over 200",
        run: |_| limits::check(&repo_root()),
    },
    Command {
        name: "rules-guard",
        about: "Fail when the change loosens a rule config/rules.toml guards, compared with RULES_BASE",
        run: |args| rules_guard::command(&repo_root(), args),
    },
    Command {
        name: "test-ratchet",
        about: "Fail when a suite has fewer passing tests than test_baseline.json; update raises it",
        run: |args| test_ratchet::command(&repo_root(), args),
    },
];

/// The repository root: two folders above this crate.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(output) => report(std::io::stdout(), &output, ExitCode::SUCCESS),
        Err(problem) => report(
            std::io::stderr(),
            &format!("xtask: {problem}"),
            ExitCode::FAILURE,
        ),
    }
}

/// Writes a command's outcome and returns its exit code. A closed pipe is
/// not worth a second failure.
fn report(mut to: impl Write, text: &str, code: ExitCode) -> ExitCode {
    let _ = writeln!(to, "{text}");
    code
}

/// Writes one line of progress to stdout.
fn say(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// Runs the command `args` names; no arguments means `help`.
fn run(args: &[String]) -> Result<String, String> {
    let name = args.first().map_or("help", String::as_str);
    let command = COMMANDS.iter().find(|c| c.name == name);
    let command = command.ok_or_else(|| format!("unknown command {name:?}\n\n{}", usage()))?;
    (command.run)(args.get(1..).unwrap_or_default())
}

/// The help text: one line per command.
fn usage() -> String {
    let width = COMMANDS
        .iter()
        .map(|c| c.name.len())
        .max()
        .unwrap_or_default();
    let line = |c: &Command| format!("  {:<width$}  {}", c.name, c.about);
    let lines: Vec<String> = COMMANDS.iter().map(line).collect();
    format!(
        "Usage: cargo xtask <command>\n\nCommands:\n{}",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn usage_lists_every_command() {
        let text = usage();
        assert!(text.starts_with("Usage: cargo xtask <command>"));
        assert!(
            COMMANDS
                .iter()
                .all(|c| text.contains(c.name) && text.contains(c.about))
        );
    }

    #[test]
    fn run_defaults_to_help() {
        assert_eq!(run(&[]), Ok(usage()));
        assert_eq!(run(&args(&["help"])), Ok(usage()));
    }

    #[test]
    fn every_command_with_arguments_refuses_ones_it_does_not_know() {
        for name in [
            "bench",
            "ci",
            "coverage",
            "keep-times",
            "rules-guard",
            "test-ratchet",
        ] {
            assert!(
                run(&args(&[name, "--no-such", "argument"])).is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn run_fails_on_an_unknown_command() {
        let problem = run(&args(&["deploy"])).unwrap_err();
        assert!(problem.starts_with("unknown command \"deploy\"") && problem.ends_with(&usage()));
    }
}

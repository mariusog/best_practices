//! The rules guard: the rules may only tighten. A change that makes a check
//! easier to pass (a lower baseline, a higher limit, one more suppression, a
//! CI step gone, a re-recorded golden digest) fails here unless a person gave
//! the pull request the `rules-change` label. `config/rules.toml` lists what
//! is guarded, and the list that judges a change is the one already merged: a
//! rule a pull request removes still judges it, and one it adds starts with
//! the next (docs/ratchets.md).

use std::fs;
use std::path::Path;
use std::process::Command;

use regex::Regex;

use crate::rules::{Rules, Snapshot, glob};

/// The guarded rules, from the repository root.
pub const RULES: &str = "config/rules.toml";
/// What a change is compared with when `RULES_BASE` names no commit.
const DEFAULT_BASE: &str = "origin/main";
/// What a repository that has never been pushed is told.
const NO_ORIGIN: &str =
    "rules-guard: this repository has no origin yet, so nothing is merged to guard.";
/// Lists the working tree: what git tracks and what it would if added.
const WORKING_TREE: [&str; 4] = ["ls-files", "--cached", "--others", "--exclude-standard"];
/// A git hook exports these, which would point git at the repository being
/// committed whatever folder it runs in.
const HOOK_VARIABLES: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];
const ADVICE: &str = "Fix the code, not the rule. If the rule itself should change, a person adds the \
rules-change label to the pull request and says why in it (docs/ratchets.md).";

/// `cargo xtask rules-guard`: compares the working tree with `RULES_BASE`.
/// `RULES_CHANGE=true`, which CI sets from the pull request's label, lets a
/// loosened rule through and still prints it.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    if !args.is_empty() {
        return Err(
            "usage: [RULES_BASE=<commit>] [RULES_CHANGE=true] cargo xtask rules-guard".to_string(),
        );
    }
    let Some(base) = base(root, std::env::var("RULES_BASE").ok()) else {
        return Ok(NO_ORIGIN.to_string());
    };
    guard(
        root,
        &base,
        std::env::var("RULES_CHANGE").is_ok_and(|label| label == "true"),
    )
}

/// The commit to compare with: the one `named`, or `origin/main`. `None` in a
/// repository that has no origin, where nothing has been merged anywhere.
fn base(root: &Path, named: Option<String>) -> Option<String> {
    named.or_else(|| git(root, &["remote", "get-url", "origin"]).map(|_| DEFAULT_BASE.to_string()))
}

/// Judges the working tree under `root` against the commit `base`.
pub fn guard(root: &Path, base: &str, waived: bool) -> Result<String, String> {
    if git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .is_none()
    {
        return Err(format!(
            "rules-guard: {base} is not a commit here; fetch it, or set RULES_BASE."
        ));
    }
    let Some(merged) = git(root, &["show", &format!("{base}:{RULES}")]) else {
        return Ok(format!(
            "rules-guard: {base} has no {RULES} yet, so nothing is guarded before this change."
        ));
    };
    let rules = Rules::parse(&merged)?;
    let globs = rules
        .globs()
        .into_iter()
        .map(glob)
        .collect::<Result<Vec<_>, _>>()?;
    let before = snapshot(root, Some(base), &globs);
    let after = snapshot(root, None, &globs);
    verdict(&rules.violations(&before, &after)?, waived)
}

/// Whether the change may merge, and what to print.
pub fn verdict(loosened: &[String], waived: bool) -> Result<String, String> {
    let found = loosened.join("\n");
    match (loosened.is_empty(), waived) {
        (true, _) => Ok("The rules are as tight as they were, or tighter.".to_string()),
        (false, true) => Ok(format!(
            "{found}\nLoosened on purpose: this pull request carries the rules-change label."
        )),
        (false, false) => Err(format!("{found}\n{ADVICE}")),
    }
}

/// The files the globs match, with their text: as committed at `at`, or as
/// they are in the working tree, where a new file counts before it is added.
/// A file that is not there is left out.
fn snapshot(root: &Path, at: Option<&str>, globs: &[Regex]) -> Snapshot {
    let listing = match at {
        Some(commit) => git(root, &["ls-tree", "-r", "--name-only", commit]),
        None => git(root, &WORKING_TREE),
    };
    let paths = listing.unwrap_or_default();
    let guarded = paths
        .lines()
        .filter(|path| globs.iter().any(|glob| glob.is_match(path)));
    guarded
        .filter_map(|path| Some((path.to_string(), read(root, at, path)?)))
        .collect()
}

fn read(root: &Path, at: Option<&str>, path: &str) -> Option<String> {
    match at {
        Some(commit) => git(root, &["show", &format!("{commit}:{path}")]),
        None => fs::read(root.join(path))
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
    }
}

/// A git command's output, or `None` when it fails.
pub fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command.args(args).current_dir(root);
    for variable in HOOK_VARIABLES {
        command.env_remove(variable);
    }
    let output = command
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[path = "rules_guard_tests.rs"]
mod tests;

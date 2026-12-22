//! Keeps file times across checkouts. A fresh clone gives every file the time
//! of the clone, and cargo rebuilds a crate whose sources are newer than its
//! last build, so a CI that keeps `target/` between runs still rebuilds every
//! crate of the workspace. `cargo xtask keep-times <record>` gives each
//! tracked file whose content is what the record last saw the time it was
//! first seen with that content. Only what changed is then newer than the
//! last build. The record lives beside the kept `target/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::rules_guard::git;

/// A file's content, as git names it, and when it was first seen (seconds
/// since the Unix epoch).
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    blob: String,
    at: u64,
}

/// `cargo xtask keep-times <record>`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let [record] = args else {
        return Err("usage: cargo xtask keep-times <record file>".to_string());
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_err(|e| e.to_string())?.as_secs();
    keep(root, Path::new(record), now)
}

/// Sets the times under `root` from `record` and writes the record anew.
pub fn keep(root: &Path, record: &Path, now: u64) -> Result<String, String> {
    let changes = git(root, &["status", "--porcelain", "--untracked-files=no"]);
    if changes.is_none_or(|changes| !changes.is_empty()) {
        return Err("keep-times: only for a clean checkout; this one has changes".to_string());
    }
    let listing = git(root, &["ls-files", "-s"]).unwrap_or_default();
    let text = fs::read_to_string(record).unwrap_or_default();
    let before = parse(&text);
    let mut after = BTreeMap::new();
    let mut kept = 0;
    for (path, blob) in listing.lines().filter_map(tracked) {
        let known = before.get(path).filter(|seen| seen.blob == blob);
        let at = known.map_or(now, |seen| seen.at);
        if known.is_some() && set_time(&root.join(path), at) {
            kept += 1;
        }
        after.insert(
            path,
            Seen {
                blob: blob.to_string(),
                at,
            },
        );
    }
    fs::write(record, render(&after)).map_err(|e| format!("{}: {e}", record.display()))?;
    let changed = after.len() - kept;
    Ok(format!(
        "keep-times: {kept} files as last seen, {changed} new or changed"
    ))
}

/// The path and blob of one line of `git ls-files -s`: `mode blob stage<TAB>path`.
fn tracked(line: &str) -> Option<(&str, &str)> {
    let (entry, path) = line.split_once('\t')?;
    Some((path, entry.split(' ').nth(1)?))
}

/// The record's lines: `blob seconds path`.
fn parse(text: &str) -> BTreeMap<&str, Seen> {
    text.lines().filter_map(seen).collect()
}

fn seen(line: &str) -> Option<(&str, Seen)> {
    let mut parts = line.splitn(3, ' ');
    let (blob, at, path) = (parts.next()?, parts.next()?, parts.next()?);
    let at = at.parse().ok()?;
    let blob = blob.to_string();
    Some((path, Seen { blob, at }))
}

fn render(record: &BTreeMap<&str, Seen>) -> String {
    let line = |(path, seen): (&&str, &Seen)| format!("{} {} {path}\n", seen.blob, seen.at);
    record.iter().map(line).collect()
}

/// Sets a file's modification time; says whether it could.
fn set_time(file: &Path, at: u64) -> bool {
    let opened = fs::File::options().write(true).open(file);
    opened.is_ok_and(|f| f.set_modified(UNIX_EPOCH + Duration::from_secs(at)).is_ok())
}

#[cfg(test)]
#[path = "times_tests.rs"]
mod tests;

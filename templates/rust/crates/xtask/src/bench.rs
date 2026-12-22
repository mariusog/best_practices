//! The performance ratchet: benchmarks, counted in instructions,
//! never get slower. Wall time on a shared machine is noise; the instructions
//! callgrind counts for one seeded run are the same every time
//! (docs/ratchets.md).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::config::{self, Bench};

/// The committed baseline: instructions per benchmark.
pub const BASELINE: &str = "bench_baseline.json";
/// How far over its baseline a benchmark may count before the check fails, in
/// thousandths: room for another machine's libc, not for slower code.
pub const TOLERANCE_PER_MILLE: u64 = 10;
/// A gain worth lowering the baseline for, in thousandths.
const GAIN_PER_MILLE: u64 = 1;
const PER_MILLE: u64 = 1000;
/// Cargo runs the benchmark binary through callgrind, which counts.
const RUNNER: &str =
    "target.'cfg(unix)'.runner=['valgrind','--tool=callgrind','--callgrind-out-file=/dev/null']";
/// What callgrind writes before the count.
const COLLECTED: &str = "Collected :";
const USAGE: &str = "usage: cargo xtask bench check|update";

type Counts = BTreeMap<String, u64>;

/// `cargo xtask bench check|update`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let config = config::load(root)?;
    let bench = config
        .bench
        .ok_or_else(|| format!("{} has no [bench]", config::CONFIG))?;
    run(root, args, &bench.names, &mut |name| {
        count(&mut counting(root, &bench, name))
    })
}

/// `command`, with the counting handed in so tests need no valgrind.
fn run(
    root: &Path,
    args: &[String],
    names: &[String],
    count: &mut dyn FnMut(&str) -> Result<u64, String>,
) -> Result<String, String> {
    let [mode] = args else {
        return Err(USAGE.to_string());
    };
    let path = root.join(BASELINE);
    match mode.as_str() {
        "check" => check(&load(&path)?, &measure(names, count)?),
        "update" => {
            let (baseline, summary) =
                lowered(load(&path).unwrap_or_default(), &measure(names, count)?);
            save(&path, &baseline)?;
            Ok(summary)
        }
        _ => Err(USAGE.to_string()),
    }
}

fn measure(
    names: &[String],
    count: &mut dyn FnMut(&str) -> Result<u64, String>,
) -> Result<Counts, String> {
    let counted = |name: &String| Ok((name.clone(), count(name)?));
    names.iter().map(counted).collect()
}

/// The cargo call that plays one benchmark once under callgrind.
fn counting(root: &Path, bench: &Bench, name: &str) -> Command {
    let mut cargo = Command::new("cargo");
    cargo.current_dir(root);
    cargo.args(["bench", "--quiet", "--locked", "--package", &bench.package]);
    cargo.args(["--bench", &bench.target, "--config", RUNNER]);
    cargo.args(["--", "--instructions", name]);
    cargo
}

/// Runs the command and reads the instructions callgrind counted.
fn count(command: &mut Command) -> Result<u64, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .map_err(|e| format!("run {program}: {e}"))?;
    let said = String::from_utf8_lossy(&output.stderr);
    collected(&said).ok_or_else(|| {
        format!(
            "{program} gave no instruction count. It needs valgrind, which the devcontainer image has.\n{}",
            said.trim_end()
        )
    })
}

/// The count in callgrind's `==1234== Collected : 57046443`.
fn collected(said: &str) -> Option<u64> {
    let line = said.lines().find(|line| line.contains(COLLECTED))?;
    line.split_whitespace().last()?.parse().ok()
}

/// Fails when a benchmark counts more than its baseline allows.
pub fn check(baseline: &Counts, counts: &Counts) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut slower = false;
    for (name, counted) in counts {
        let Some(held) = baseline.get(name).filter(|held| **held > 0) else {
            return Err(format!(
                "{BASELINE} has no number for {name}: run cargo xtask bench update"
            ));
        };
        slower |= over(*counted, *held);
        lines.push(format!(
            "  {name}: {counted} instructions, the baseline is {held}{}",
            note(*counted, *held)
        ));
    }
    let report = lines.join("\n");
    if slower {
        return Err(format!(
            "bench: a benchmark got slower than {BASELINE} allows\n{report}\n{ADVICE}"
        ));
    }
    Ok(format!("bench: no benchmark got slower\n{report}"))
}

const ADVICE: &str = "Find what got slower and fix it: callgrind_annotate on a run with --callgrind-out-file names \
the functions. If a rule change costs the instructions, raise the number by hand and say why in the pull request.";

/// Whether `counted` is past the baseline by more than the tolerance.
fn over(counted: u64, held: u64) -> bool {
    u128::from(counted) * u128::from(PER_MILLE)
        > u128::from(held) * u128::from(PER_MILLE + TOLERANCE_PER_MILLE)
}

/// Whether `counted` is under the baseline by enough to record.
fn gained(counted: u64, held: u64) -> bool {
    u128::from(counted) * u128::from(PER_MILLE)
        <= u128::from(held) * u128::from(PER_MILLE - GAIN_PER_MILLE)
}

fn note(counted: u64, held: u64) -> &'static str {
    if over(counted, held) {
        "  <- slower"
    } else if gained(counted, held) {
        "  (lower it: cargo xtask bench update)"
    } else {
        ""
    }
}

/// The baseline with every benchmark lowered to its count where that is
/// lower, and new benchmarks added. It never raises one.
pub fn lowered(mut baseline: Counts, counts: &Counts) -> (Counts, String) {
    let mut lines = Vec::new();
    for (name, counted) in counts {
        let held = baseline.get(name).copied().filter(|held| *held > 0);
        match held {
            None => lines.push(format!("  {name}: new at {counted}")),
            Some(held) if *counted < held => lines.push(format!("  {name}: {held} -> {counted}")),
            Some(held) if *counted > held => {
                lines.push(format!("  {name}: stays {held}, counted {counted}"));
                continue;
            }
            Some(_) => continue,
        }
        baseline.insert(name.clone(), *counted);
    }
    let summary = if lines.is_empty() {
        "  nothing to lower".to_string()
    } else {
        lines.join("\n")
    };
    (baseline, format!("bench: {BASELINE}\n{summary}"))
}

fn load(path: &Path) -> Result<Counts, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| {
        format!(
            "{} is not a map of benchmark to instructions: {e}",
            path.display()
        )
    })
}

fn save(path: &Path, baseline: &Counts) -> Result<(), String> {
    let text = serde_json::to_string_pretty(baseline).map_err(|e| e.to_string())?;
    fs::write(path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
#[path = "bench_tests.rs"]
mod tests;

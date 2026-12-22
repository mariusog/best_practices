//! The coverage ratchet: blended coverage never drops, and never goes under
//! the floor (docs/ratchets.md). The baseline is a running maximum; lower it
//! by hand, in the same pull request, when a drop is intended.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::CONFIG;
use crate::coverage_parts::{self, Parts, blend};

/// The committed baseline.
pub const BASELINE: &str = "coverage_baseline.json";
/// The verdict CI reads back for its job summary.
pub const CHECK_REPORT: &str = "tmp/coverage_check.json";
/// Blended coverage may never be under this, whatever the baseline says.
pub const FLOOR_PCT: u64 = 95;
/// How far coverage may drop below the baseline, in percentage points.
const TOLERANCE_PP: u64 = 0;
const HUNDREDTHS: f64 = 100.0;

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    pub blended_pct: f64,
    #[serde(default)]
    pub parts: Parts,
}

/// What `check` decided, in the keys the job summary step reads.
#[derive(Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub blended_pct: f64,
    pub baseline_pct: Option<f64>,
    pub delta_pct: Option<f64>,
    pub floor_pct: u64,
    pub tolerance_pp: u64,
    pub passed: bool,
    pub reason: String,
    pub parts: Vec<PartLine>,
}

/// One part's row in the job summary.
#[derive(Debug, PartialEq, Serialize)]
pub struct PartLine {
    pub name: String,
    pub pct: f64,
    pub baseline_pct: Option<f64>,
}

/// `cargo xtask coverage check|update`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let parts = coverage_parts::read(root)?;
    let path = root.join(BASELINE);
    match args.first().map(String::as_str) {
        Some("check") if args.len() == 1 => {
            let verdict = gate(&parts, load(&path)?.as_ref());
            save(&root.join(CHECK_REPORT), &verdict)?;
            if verdict.passed {
                Ok(verdict.reason)
            } else {
                Err(verdict.reason)
            }
        }
        Some("update") if args.len() == 1 => update(&path, &parts),
        _ => Err("usage: cargo xtask coverage <check|update>".to_string()),
    }
}

fn pct(hundredths: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a percentage in hundredths is at most 10000"
    )]
    let value = hundredths as f64;
    value / HUNDREDTHS
}

fn hundredths(pct: f64) -> u64 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a percentage is between 0 and 100"
    )]
    let value = (pct.clamp(0.0, HUNDREDTHS) * HUNDREDTHS).round() as u64;
    value
}

/// Passes when blended coverage is at or over both the floor and the baseline.
pub fn gate(parts: &Parts, baseline: Option<&Baseline>) -> Verdict {
    let now = blend(parts).hundredths();
    let held = baseline.map(|b| hundredths(b.blended_pct));
    let (passed, reason) = match missing(parts, baseline) {
        Some(reason) => (false, reason),
        None => decide(now, held, &fallen(parts, baseline)),
    };
    Verdict {
        blended_pct: pct(now),
        baseline_pct: held.map(pct),
        delta_pct: held
            .map(|held| pct(now) - pct(held))
            .map(|d| (d * HUNDREDTHS).round() / HUNDREDTHS),
        floor_pct: FLOOR_PCT,
        tolerance_pp: TOLERANCE_PP,
        passed,
        reason,
        parts: part_lines(parts, baseline),
    }
}

fn decide(now: u64, held: Option<u64>, fallen: &str) -> (bool, String) {
    let now_pct = pct(now);
    if now < FLOOR_PCT * 100 {
        return (
            false,
            format!("Coverage {now_pct}% is below the hard floor of {FLOOR_PCT}%.{fallen}"),
        );
    }
    let Some(held) = held else {
        return (
            true,
            format!("Coverage {now_pct}% clears the {FLOOR_PCT}% floor (no baseline on file yet)."),
        );
    };
    let held_pct = pct(held);
    if now + TOLERANCE_PP * 100 < held {
        let advice = "Add tests, or lower the committed baseline in this pull request if the drop is intended.";
        return (
            false,
            format!(
                "Coverage {now_pct}% is below the baseline of {held_pct}% and no drop is allowed.{fallen} {advice}"
            ),
        );
    }
    (
        true,
        format!(
            "Coverage {now_pct}% holds the {held_pct}% baseline and clears the {FLOOR_PCT}% floor."
        ),
    )
}

/// Why the check fails when a part the baseline records is no longer measured:
/// leaving a language out must not raise the blend.
fn missing(parts: &Parts, baseline: Option<&Baseline>) -> Option<String> {
    let held = baseline?.parts.keys();
    let gone: Vec<&str> = held
        .filter(|name| !parts.contains_key(*name))
        .map(String::as_str)
        .collect();
    (!gone.is_empty()).then(|| {
        format!(
            "{BASELINE} records coverage for {}, which {CONFIG} no longer measures.",
            gone.join(", ")
        )
    })
}

/// Names the parts whose own coverage is under what the baseline recorded.
fn fallen(parts: &Parts, baseline: Option<&Baseline>) -> String {
    let lines = part_lines(parts, baseline);
    let fell: Vec<String> = lines
        .iter()
        .filter_map(|line| Some((line, line.baseline_pct?)))
        .filter(|(line, held)| line.pct < *held)
        .map(|(line, held)| format!("{} fell from {held}% to {}%", line.name, line.pct))
        .collect();
    if fell.is_empty() {
        String::new()
    } else {
        format!(" {}.", fell.join(", "))
    }
}

fn part_lines(parts: &Parts, baseline: Option<&Baseline>) -> Vec<PartLine> {
    let held = |name: &String| {
        baseline
            .and_then(|b| b.parts.get(name))
            .map(|p| pct(p.hundredths()))
    };
    parts
        .iter()
        .map(|(name, part)| PartLine {
            name: name.clone(),
            pct: pct(part.hundredths()),
            baseline_pct: held(name),
        })
        .collect()
}

/// Raises the baseline to the measured coverage when that is higher. It never lowers it.
fn update(path: &Path, parts: &Parts) -> Result<String, String> {
    let now = blend(parts).hundredths();
    let held = load(path)?.map(|b| hundredths(b.blended_pct));
    if let Some(held) = held.filter(|held| now <= *held) {
        let (now, held) = (pct(now), pct(held));
        return Ok(format!(
            "coverage: baseline unchanged, {now}% does not beat {held}%"
        ));
    }
    save(
        path,
        &Baseline {
            blended_pct: pct(now),
            parts: parts.clone(),
        },
    )?;
    Ok(format!("coverage: baseline raised to {}%", pct(now)))
}

/// The baseline, or `None` before the first one. A file that is there but
/// unreadable is an error: the ratchet must not quietly stop holding anything.
fn load(path: &Path) -> Result<Option<Baseline>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let baseline = serde_json::from_str(&text)
        .map_err(|e| format!("{} is not a coverage baseline: {e}", path.display()))?;
    Ok(Some(baseline))
}

fn save(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;

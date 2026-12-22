//! What the rules guard decides: given the guarded files before and after a
//! change, which rules were loosened. Reading the files is `rules_guard`.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde::Deserialize;

/// The guarded rules, as `config/rules.toml` lists them.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// The first capture is a number that may only rise, or only fall.
    #[serde(default)]
    pub numbers: Vec<Rule>,
    /// The matches may not become more; with `each`, what that finds inside every match.
    #[serde(default)]
    pub counts: Vec<Rule>,
    /// The first capture of each match is an entry that may not disappear.
    #[serde(default)]
    pub lists: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    /// A path or a glob: `*` stays inside a folder, `**/` crosses them, `{a,b}` is either.
    pub files: String,
    pub pattern: String,
    pub may: Option<Direction>,
    pub each: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Rise,
    Fall,
}

/// The guarded files' text by path.
pub type Snapshot = BTreeMap<String, String>;

/// How many lost entries a sentence names before it only counts the rest.
const ENTRIES_NAMED: usize = 5;
/// How much of one entry a sentence shows.
const ENTRY_WIDTH: usize = 80;

impl Rules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/rules.toml: {e}"))
    }

    /// Every `files` glob in the rules.
    pub fn globs(&self) -> Vec<&str> {
        let all = self.numbers.iter().chain(&self.counts).chain(&self.lists);
        all.map(|rule| rule.files.as_str()).collect()
    }

    /// One sentence for every rule loosened between the two snapshots.
    pub fn violations(&self, before: &Snapshot, after: &Snapshot) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        for (rules, judge) in [
            (&self.numbers, number as Judge),
            (&self.counts, count),
            (&self.lists, list),
        ] {
            for rule in rules {
                let judged = Judged::new(rule, before, after)?;
                found.extend(judge(rule, &judged)?);
            }
        }
        Ok(found)
    }
}

type Judge = fn(&Rule, &Judged) -> Result<Option<String>, String>;

/// A rule's pattern and the text it reads, before and after.
struct Judged {
    pattern: Regex,
    was: String,
    now: String,
}

impl Judged {
    fn new(rule: &Rule, before: &Snapshot, after: &Snapshot) -> Result<Self, String> {
        let files = glob(&rule.files)?;
        let text = |snapshot: &Snapshot| {
            let matching = snapshot.iter().filter(|(path, _)| files.is_match(path));
            matching
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        Ok(Self {
            pattern: regex(rule, &rule.pattern)?,
            was: text(before),
            now: text(after),
        })
    }

    fn first_number(&self, text: &str) -> Option<f64> {
        self.pattern.captures(text)?.get(1)?.as_str().parse().ok()
    }

    fn entries<'t>(&self, text: &'t str) -> Vec<&'t str> {
        let captures = self.pattern.captures_iter(text);
        captures
            .filter_map(|found| found.get(1))
            .map(|entry| entry.as_str())
            .collect()
    }
}

fn regex(rule: &Rule, pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|e| format!("rule {:?}: {e}", rule.name))
}

/// A number that may only rise, or only fall.
fn number(rule: &Rule, judged: &Judged) -> Result<Option<String>, String> {
    let may = rule.may.ok_or_else(|| {
        format!(
            "rule {:?}: a number needs may = \"rise\" or \"fall\"",
            rule.name
        )
    })?;
    let Some(was) = judged.first_number(&judged.was) else {
        return Ok(None);
    };
    let Some(now) = judged.first_number(&judged.now) else {
        return Ok(Some(format!("{} is gone from {}.", rule.name, rule.files)));
    };
    let (loosened, word) = match may {
        Direction::Rise => (now < was, "rise"),
        Direction::Fall => (now > was, "fall"),
    };
    Ok(loosened.then(|| {
        format!(
            "{} may only {word}: it went from {was} to {now}.",
            rule.name
        )
    }))
}

/// Occurrences that may not become more.
fn count(rule: &Rule, judged: &Judged) -> Result<Option<String>, String> {
    let each = rule
        .each
        .as_deref()
        .map(|each| regex(rule, each))
        .transpose()?;
    let occurrences = |text: &str| -> usize {
        let matches = judged.pattern.find_iter(text);
        matches
            .map(|found| {
                each.as_ref()
                    .map_or(1, |each| each.find_iter(found.as_str()).count())
            })
            .sum()
    };
    let (was, now) = (occurrences(&judged.was), occurrences(&judged.now));
    Ok((now > was).then(|| format!("{} may not grow: there were {was}, now {now}.", rule.name)))
}

/// Entries that may not disappear.
fn list(rule: &Rule, judged: &Judged) -> Result<Option<String>, String> {
    let now: BTreeSet<&str> = judged.entries(&judged.now).into_iter().collect();
    let was = judged.entries(&judged.was);
    let mut gone: Vec<&str> = was
        .into_iter()
        .filter(|entry| !now.contains(entry))
        .collect();
    gone.dedup();
    if gone.is_empty() {
        return Ok(None);
    }
    let named: Vec<String> = gone
        .iter()
        .take(ENTRIES_NAMED)
        .map(|entry| shortened(entry))
        .collect();
    let more = gone.len().saturating_sub(ENTRIES_NAMED);
    let rest = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    Ok(Some(format!(
        "{} may not lose an entry: {}{rest}.",
        rule.name,
        named.join(", ")
    )))
}

fn shortened(entry: &str) -> String {
    if entry.chars().count() <= ENTRY_WIDTH {
        return entry.to_string();
    }
    format!("{}...", entry.chars().take(ENTRY_WIDTH).collect::<String>())
}

/// A glob as a regular expression over a whole path.
pub fn glob(glob: &str) -> Result<Regex, String> {
    let mut pattern = String::from("^");
    let mut rest = glob;
    while let Some(c) = rest.chars().next() {
        let (piece, used) = match c {
            _ if rest.starts_with("**/") => ("(?:.*/)?".to_string(), 3),
            '*' => ("[^/]*".to_string(), 1),
            '?' => ("[^/]".to_string(), 1),
            '{' => ("(?:".to_string(), 1),
            '}' => (")".to_string(), 1),
            ',' => ("|".to_string(), 1),
            _ => (regex::escape(&c.to_string()), c.len_utf8()),
        };
        pattern.push_str(&piece);
        rest = &rest[used..];
    }
    Regex::new(&format!("{pattern}$")).map_err(|e| format!("files glob {glob:?}: {e}"))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;

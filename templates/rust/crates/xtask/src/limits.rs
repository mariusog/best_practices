//! The size limits clippy has no lint for: lines in a file, and lines in an
//! `impl`, `trait` or inline module (CLAUDE.md, Hard Limits).

use std::fs;
use std::path::{Path, PathBuf};

/// The longest `.rs` file allowed, in lines.
pub const MAX_FILE_LINES: usize = 300;
/// The longest `impl`, `trait` or inline module allowed, in lines.
pub const MAX_BLOCK_LINES: usize = 200;
/// How deep the search for `.rs` files goes below `crates/`.
const MAX_DEPTH: usize = 12;
const BLOCK_KEYWORDS: [&str; 3] = ["impl", "trait", "mod"];

/// Checks every `.rs` file under `root/crates`. `Ok` is a one-line summary;
/// `Err` lists each file or block over its limit.
pub fn check(root: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    collect(&root.join("crates"), MAX_DEPTH, &mut files)?;
    files.sort();
    let mut problems = Vec::new();
    for file in &files {
        let source =
            fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
        let name = file
            .strip_prefix(root)
            .unwrap_or(file)
            .display()
            .to_string();
        problems.extend(violations(&name, &source));
    }
    if problems.is_empty() {
        let (files, file_max, block_max) = (files.len(), MAX_FILE_LINES, MAX_BLOCK_LINES);
        Ok(format!(
            "limits: {files} files within {file_max} lines, blocks within {block_max}"
        ))
    } else {
        Err(format!(
            "size limits broken:\n{}\nSplit the file or the block.",
            problems.join("\n")
        ))
    }
}

/// Adds every `.rs` file below `dir` to `files`, skipping build output.
fn collect(dir: &Path, depth: usize, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .path();
        if path.is_dir() && depth > 0 && path.file_name().is_some_and(|n| n != "target") {
            collect(&path, depth - 1, files)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

/// What in `source` is over a limit, one line of text each.
pub fn violations(name: &str, source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    if lines.len() > MAX_FILE_LINES {
        found.push(format!(
            "  {name}: {} lines, the limit is {MAX_FILE_LINES}",
            lines.len()
        ));
    }
    for (start, line) in lines.iter().enumerate() {
        let Some(len) = block_len(&lines[start..]).filter(|len| *len > MAX_BLOCK_LINES) else {
            continue;
        };
        let (at, head) = (start + 1, line.trim().trim_end_matches('{').trim());
        found.push(format!(
            "  {name}:{at}: `{head}` is {len} lines, the limit is {MAX_BLOCK_LINES}"
        ));
    }
    found
}

/// The length of the block that opens on the first line, if that line opens
/// an `impl`, `trait` or inline module. rustfmt closes a block with a lone
/// `}` at the indentation it opened on.
fn block_len(lines: &[&str]) -> Option<usize> {
    let first = lines.first()?;
    let code = first.trim_start();
    let item = code
        .strip_prefix("pub ")
        .or_else(|| visibility_end(code))
        .unwrap_or(code);
    let item = item.strip_prefix("unsafe ").unwrap_or(item);
    let keyword = item.split(|c: char| !c.is_alphanumeric()).next()?;
    if !BLOCK_KEYWORDS.contains(&keyword) || !first.trim_end().ends_with('{') {
        return None;
    }
    let close = format!("{}}}", &first[..first.len() - code.len()]);
    lines
        .iter()
        .position(|l| l.trim_end() == close)
        .map(|end| end + 1)
}

/// The rest of an item after a `pub(...)` visibility.
fn visibility_end(code: &str) -> Option<&str> {
    let rest = code.strip_prefix("pub(")?;
    rest.split_once(") ").map(|(_, item)| item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(lines: usize) -> String {
        "    let _ = 1;\n".repeat(lines)
    }

    #[test]
    fn a_file_at_the_limit_passes_and_one_over_fails() {
        assert!(violations("a.rs", &"// x\n".repeat(MAX_FILE_LINES)).is_empty());
        let over = violations("a.rs", &"// x\n".repeat(MAX_FILE_LINES + 1));
        assert_eq!(over, ["  a.rs: 301 lines, the limit is 300"]);
    }

    #[test]
    fn an_impl_at_the_limit_passes_and_one_over_fails() {
        let block = |inner: usize| format!("struct A;\n\nimpl A {{\n{}}}\n", body(inner));
        assert!(violations("a.rs", &block(MAX_BLOCK_LINES - 2)).is_empty());
        let over = violations("a.rs", &block(MAX_BLOCK_LINES - 1));
        assert_eq!(over, ["  a.rs:3: `impl A` is 201 lines, the limit is 200"]);
    }

    #[test]
    fn traits_and_inline_modules_count_at_any_visibility_and_depth() {
        let nested = format!(
            "mod outer {{\n    pub(crate) mod inner {{\n{}    }}\n}}\n",
            body(200)
        );
        let found = violations("a.rs", &nested);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[1].contains("a.rs:2: `pub(crate) mod inner` is 202 lines"));
        let generic = format!("pub unsafe trait T<X> {{\n{}}}\n", body(200));
        assert_eq!(violations("a.rs", &generic).len(), 1);
    }

    #[test]
    fn other_items_are_not_blocks() {
        let function = format!("fn implement() {{\n{}}}\n", body(250));
        assert!(violations("a.rs", &function).is_empty());
        assert_eq!(block_len(&["mod tests;"]), None);
        assert_eq!(block_len(&["    // impl notes {"]), None);
        assert_eq!(block_len(&[]), None);
    }

    #[test]
    fn check_reports_a_missing_crates_folder() {
        let problem = check(Path::new("/nonexistent")).unwrap_err();
        assert!(problem.starts_with("read /nonexistent/crates"));
    }

    #[test]
    fn check_passes_on_this_repository() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let summary = check(&root).unwrap();
        assert!(summary.starts_with("limits: ") && summary.ends_with("blocks within 200"));
    }
}

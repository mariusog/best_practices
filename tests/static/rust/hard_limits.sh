#!/usr/bin/env bash
# The Rust profile holds the hard limits of CLAUDE.md: 300 lines a file, 200 a block, 30 a function,
# and config/rules.toml guards each of them.
ROOT="${1:-.}"
T="$ROOT/templates/rust"
status=0
expect() {
    if ! grep -qE "$2" "$T/$1"; then
        echo "templates/rust/$1: no line matches $2"
        status=1
    fi
}
expect clippy.toml '^too-many-lines-threshold = 30$'
expect crates/xtask/src/limits.rs 'MAX_FILE_LINES: usize = 300;'
expect crates/xtask/src/limits.rs 'MAX_BLOCK_LINES: usize = 200;'
expect Cargo.toml '^too_many_lines = "deny"$'
expect Cargo.toml '^unsafe_code = "forbid"$'
expect config/rules.toml 'too-many-lines-threshold'
expect config/rules.toml 'MAX_FILE_LINES'
expect config/rules.toml 'MAX_BLOCK_LINES'
for limit in "300 lines max per file" "200 lines max per class" "30 lines max per method"; do
    if ! grep -q "$limit" "$ROOT/CLAUDE.md"; then
        echo "CLAUDE.md no longer says: $limit"
        status=1
    fi
done
exit $status

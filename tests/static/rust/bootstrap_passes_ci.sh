#!/usr/bin/env bash
# ./bootstrap.sh <dir> --lang rust gives a repository with the Rust workflow, hooks and tooling table, where
# bin/ci passes. The run of bin/ci needs cargo and the tools the profile's devcontainer installs; without them
# only the layout is checked.
ROOT="$(cd "${1:-.}" && pwd)"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
TARGET="$WORK/project"
status=0

"$ROOT/bootstrap.sh" "$TARGET" --lang rust > "$WORK/bootstrap.log" 2>&1 || { echo "bootstrap.sh failed:"; tail -5 "$WORK/bootstrap.log"; exit 1; }

holds() {
    if ! grep -q "$2" "$TARGET/$1" 2>/dev/null; then
        echo "$1: expected $2"
        status=1
    fi
}
holds .github/workflows/ci.yml 'cargo xtask limits'
holds .claude/hooks/pre-commit.sh 'cargo test'
holds .claude/hooks/lint-after-edit.sh 'cargo clippy'
holds .claude/hooks/sync-agents.sh 'best_practices'
holds .claude/settings.json 'pre-commit.sh'
holds CLAUDE.md 'cargo xtask rules-guard'
holds xtask.toml 'Rules may only tighten'
if grep -q 'python -m pytest tests/ -q --tb=line -m "not slow" 2>&1 \\| tail -20' "$TARGET/CLAUDE.md"; then
    echo "CLAUDE.md: the tooling table still has the Python rows"
    status=1
fi
if ! cmp -s "$ROOT/templates/rust/crates/xtask/src/main.rs" "$TARGET/crates/xtask/src/main.rs"; then
    echo "crates/xtask is not the profile's copy"
    status=1
fi
[ -d "$TARGET/src" ] && { echo "a Rust repository gets no top-level src/"; status=1; }
[ -x "$TARGET/bin/ci" ] || { echo "bin/ci is not executable"; status=1; }

export PATH="$HOME/.cargo/bin:$PATH"
for tool in cargo cargo-nextest cargo-llvm-cov cargo-deny cargo-audit osv-scanner; do
    command -v "$tool" > /dev/null 2>&1 || { echo "skipped bin/ci: no $tool"; exit $status; }
done
if ! (cd "$TARGET" && CARGO_TARGET_DIR="$WORK/target" ./bin/ci > "$WORK/ci.log" 2>&1); then
    echo "bin/ci failed in the bootstrapped repository:"
    tail -15 "$WORK/ci.log"
    status=1
fi
exit $status

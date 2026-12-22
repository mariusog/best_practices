#!/usr/bin/env bash
# The Rust profile holds every file bootstrap.sh --lang rust lays down, and what must run is executable.
ROOT="${1:-.}"
T="$ROOT/templates/rust"
status=0
for file in Cargo.toml Cargo.lock rust-toolchain.toml clippy.toml rustfmt.toml deny.toml xtask.toml tooling.md \
    coverage_baseline.json test_baseline.json config/rules.toml bin/ci .cargo/config.toml .config/nextest.toml \
    .github/workflows/ci.yml .github/dependabot.yml .claude/hooks/lint-after-edit.sh .claude/hooks/pre-commit.sh \
    .devcontainer/devcontainer.json .devcontainer/post-create.sh docs/rust.md docs/ratchets.md docs/upstream.md \
    crates/xtask/Cargo.toml crates/xtask/src/main.rs crates/app/Cargo.toml crates/app/src/lib.rs \
    crates/app/src/constants.rs; do
    if [ ! -f "$T/$file" ]; then
        echo "templates/rust/$file: missing"
        status=1
    fi
done
for script in bin/ci .claude/hooks/lint-after-edit.sh .claude/hooks/pre-commit.sh .devcontainer/post-create.sh; do
    if [ ! -x "$T/$script" ]; then
        echo "templates/rust/$script: not executable"
        status=1
    fi
done
exit $status

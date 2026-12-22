#!/usr/bin/env bash
set -uo pipefail
# Block git commit if the touched crates' tests or the size limits fail.
# Claude Code hook: reads JSON from stdin, exit 2 to block.

command -v jq >/dev/null 2>&1 || { echo "Error: jq is required for Claude Code hooks" >&2; exit 1; }

INPUT=$(cat)
COMMAND=$(printf '%s' "$INPUT" | jq -r '.tool_input.command')
CWD=$(printf '%s' "$INPUT" | jq -r '.cwd // empty')

# The directory a commit runs in: the last `cd` before `git commit`, else the
# session's working directory.
commit_dir() {
  local dir
  dir=$(printf '%s' "${COMMAND%%git commit*}" | grep -oE '(^|[;&|(] *)cd +("[^"]+"|[^ ;&|)]+)' | tail -1 |
    sed -E 's/^.*cd +//; s/^"//; s/"$//')
  dir=${dir:-$CWD}
  dir=${dir/#\~/$HOME}
  case $dir in
    /*) printf '%s' "$dir" ;;
    *) printf '%s' "${CWD:-$PWD}/$dir" ;;
  esac
}

# A commit in another repository (another project, or a clone beside this
# one) has nothing to do with this one's tests. Any doubt counts as this one.
commits_elsewhere() {
  local here there
  there=$(git -C "$(commit_dir)" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  here=$(git -C "$CLAUDE_PROJECT_DIR" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  [ "$here" != "$there" ]
}

# Every path that differs from HEAD where the commit runs: staged, unstaged
# and untracked. The hook runs before the command, so a `git add` chained in
# front of the commit has not happened yet; anything the commit could hold is
# in this list.
changed_paths() {
  git -C "$(commit_dir)" status --porcelain --untracked-files=all 2>/dev/null | cut -c4- | sed 's/^.* -> //; s/^"//; s/"$//'
}

# The cargo arguments that pick the touched crates: the whole workspace when a
# file every crate shares changed (or the list is unknown), nothing when no
# Rust did.
rust_packages() {
  if printf '%s\n' "$CHANGED" | grep -qE "$RUST_SHARED" || [ -z "$CHANGED" ]; then
    printf '%s' '--workspace'
    return
  fi
  local dir name
  for dir in $(printf '%s\n' "$CHANGED" | grep -oE '^crates/[^/]+' | sort -u); do
    name=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$CLAUDE_PROJECT_DIR/$dir/Cargo.toml" 2>/dev/null | head -1)
    [ -n "$name" ] && printf -- '--package %s ' "$name"
  done
  # crates/xtask holds the tests that keep xtask.toml and config/rules.toml in step with the workflow.
  printf '%s\n' "$CHANGED" | grep -qE '^(\.github/workflows/ci\.yml|xtask\.toml|config/rules\.toml)$' && printf -- '--package xtask'
}

# Files every crate's build or tests read. Add a data file several crates' tests read.
RUST_SHARED='^(Cargo\.toml|Cargo\.lock|rust-toolchain\.toml|clippy\.toml|\.cargo/)'

if [[ "$COMMAND" == *"git commit"* ]] && commits_elsewhere; then
  echo "pre-commit: the commit is in $(commit_dir), outside this repository; not running its tests" >&2
  exit 0
fi

if [[ "$COMMAND" == *"git commit"* ]]; then
  CHANGED=$(changed_paths)
  export PATH="$HOME/.cargo/bin:$PATH"
  PACKAGES=$(rust_packages)
  if [ -n "$PACKAGES" ] && [ -f "$CLAUDE_PROJECT_DIR/Cargo.toml" ]; then
    # shellcheck disable=SC2086 # PACKAGES is a list of cargo arguments
    RESULT=$(cd "$CLAUDE_PROJECT_DIR" && { cargo test $PACKAGES --locked 2>&1 && cargo xtask limits 2>&1; } | grep -vE '^(test .* ok|running |$)' | tail -15; exit "${PIPESTATUS[0]}")
    EXIT=$?
    if [ $EXIT -ne 0 ]; then
      echo "BLOCKED: Rust tests and size limits must pass before committing." >&2
      echo "$RESULT" >&2
      exit 2
    fi
  fi
fi

exit 0

#!/usr/bin/env bash
set -uo pipefail
# Format and lint a Rust file after an edit or write.
# Claude Code hook: reads JSON from stdin. An offense goes back to the agent
# (exit 2); a clean file is silent. cargo only rebuilds what the edit changed.

command -v jq >/dev/null 2>&1 || { echo "Warning: jq not found, skipping lint hook" >&2; exit 0; }

INPUT=$(cat)
FILE_PATH=$(printf '%s' "$INPUT" | jq -r '.tool_input.file_path')

if [[ "$FILE_PATH" == *.rs ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
  CRATE_DIR=$(printf '%s' "$FILE_PATH" | grep -oE '^.*/crates/[^/]+')
  if [ -f "$CRATE_DIR/Cargo.toml" ] && command -v cargo >/dev/null 2>&1; then
    PACKAGE=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$CRATE_DIR/Cargo.toml" | head -1)
    cd "$CRATE_DIR" || exit 0
    rustfmt "$FILE_PATH" 2>&1 | tail -5
    if ! RESULT=$(cargo clippy --package "$PACKAGE" --all-targets --locked --message-format=short -- -D warnings 2>&1); then
      echo "clippy refuses $PACKAGE after the edit to ${FILE_PATH#"$CRATE_DIR"/}:" >&2
      printf '%s\n' "$RESULT" | grep -E '(error|warning)' | grep -v '^error: could not compile' | head -10 >&2
      exit 2
    fi
  fi
fi

exit 0

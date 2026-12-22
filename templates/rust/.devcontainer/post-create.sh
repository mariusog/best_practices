#!/usr/bin/env bash
set -euo pipefail

# The tools bin/ci runs, as prebuilt binaries: compiling them takes minutes each. Keep the versions in step with
# the "Install the Rust tools" step of .github/workflows/ci.yml. The release assets that carry a checksum are
# verified against it; cargo-llvm-cov and cargo-audit publish none.
CARGO_AUDIT_VERSION=0.23.0
CARGO_LLVM_COV_VERSION=0.9.4
CARGO_NEXTEST_VERSION=0.9.154
CARGO_DENY_VERSION=0.22.3
OSV_SCANNER_VERSION=2.8.0

BIN="${CARGO_HOME:-$HOME/.cargo}/bin"
fetch() { curl --proto '=https' --tlsv1.2 -fsSL "$@"; }
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"

sudo apt-get update && sudo apt-get install -y --no-install-recommends jq

rustup component add clippy rustfmt llvm-tools

fetch "https://github.com/taiki-e/cargo-llvm-cov/releases/download/v${CARGO_LLVM_COV_VERSION}/cargo-llvm-cov-x86_64-unknown-linux-musl.tar.gz" \
  | tar -xz -C "$BIN"

AUDIT="cargo-audit-x86_64-unknown-linux-musl-v${CARGO_AUDIT_VERSION}"
fetch "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv${CARGO_AUDIT_VERSION}/${AUDIT}.tgz" \
  | tar -xz --strip-components=1 -C "$BIN" "${AUDIT}/cargo-audit"

NEXTEST="cargo-nextest-${CARGO_NEXTEST_VERSION}-x86_64-unknown-linux-gnu"
NEXTEST_URL="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${CARGO_NEXTEST_VERSION}/${NEXTEST}"
fetch -O "${NEXTEST_URL}.tar.gz"
echo "$(fetch "${NEXTEST_URL}.sha256" | cut -d' ' -f1)  ${NEXTEST}.tar.gz" | sha256sum -c -
tar -xzf "${NEXTEST}.tar.gz" -C "$BIN"

DENY="cargo-deny-${CARGO_DENY_VERSION}-x86_64-unknown-linux-musl"
DENY_URL="https://github.com/EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/${DENY}"
fetch -O "${DENY_URL}.tar.gz"
echo "$(fetch "${DENY_URL}.tar.gz.sha256" | cut -d' ' -f1)  ${DENY}.tar.gz" | sha256sum -c -
tar -xzf "${DENY}.tar.gz" --strip-components=1 -C "$BIN" "${DENY}/cargo-deny"

OSV_URL="https://github.com/google/osv-scanner/releases/download/v${OSV_SCANNER_VERSION}"
fetch -O "${OSV_URL}/osv-scanner_linux_amd64"
fetch -O "${OSV_URL}/osv-scanner_SHA256SUMS"
grep " osv-scanner_linux_amd64$" osv-scanner_SHA256SUMS | sha256sum -c -
install -m 0755 osv-scanner_linux_amd64 "$BIN/osv-scanner"

cd "$OLDPWD"

# Compose the shared agent roles so the first Claude Code session has them
bash .claude/hooks/sync-agents.sh

echo "DevContainer ready — $(rustc --version), $(cargo nextest --version | head -1)"

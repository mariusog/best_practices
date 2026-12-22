| Tool | Command | Notes |
|------|---------|-------|
| **Test (fast)** | `cargo test --workspace 2>&1 \| tail -20` | Every crate, from any directory; `-p <crate>` for one. |
| **Test (debug)** | `cargo test -p <crate> words_of_the_test_name 2>&1 \| tail -40` | Only for investigating a specific failure. |
| **Run every check** | `bin/ci` (or `cargo xtask ci`) | The one list of required checks, `[ci]` in `xtask.toml`, in CI's order, stopping at the first failure. `bin/ci --list` prints the names. A new check goes in that list and in `.github/workflows/ci.yml` under the same name, or a test fails. |
| **Lint** | `cargo clippy --workspace --all-targets -- -D warnings` | The lints are in the root `Cargo.toml` (`[workspace.lints]`) and `clippy.toml`; every crate takes them with `[lints] workspace = true`. Suppress only with `#[expect(lint, reason = "...")]`, never `#[allow]`. |
| **Format** | `cargo fmt --all` | Check only: `cargo fmt --all --check`. Run it before the lint and the size limits. |
| **Size limits** | `cargo xtask limits` | Fails on a `.rs` file over 300 lines or an `impl`, `trait` or inline module over 200. clippy holds the 30-line function limit. |
| **Type check** | `cargo check --workspace --all-targets` | The compiler; clippy runs it too. |
| **Security scan** | `cargo audit --deny warnings` | Lock file against the OSV database: `osv-scanner scan source --lockfile Cargo.lock`. |
| **Dependency rules** | `cargo deny check` | Rules in `deny.toml`: crates only from crates.io, licences only from its allow-list, no advisory. |
| **Coverage ratchet** | `cargo xtask coverage check` | Fails when line coverage is under `coverage_baseline.json` or under 95%. Reads the report of the last full run (`bin/ci` writes it). `cargo xtask coverage update` raises the baseline. See `docs/ratchets.md`. |
| **Test ratchet** | `cargo xtask test-ratchet` | Fails when a suite has fewer passing tests than `test_baseline.json`. `cargo xtask test-ratchet update` raises the baseline. |
| **Rules guard** | `cargo xtask rules-guard` | Fails when the change loosens a rule `config/rules.toml` guards, compared with `origin/main`. Fix the code, not the rule. Only a person may let it through, with the `rules-change` label; never add the label yourself. |
| **Repo tooling** | `cargo xtask help` | `crates/xtask`; what it knows about this repository is in `xtask.toml`. `docs/upstream.md` says where it comes from. |
| **Log analysis** | `<your-tool> <log> --brief 2>&1 \| tail -15` | Configure per-project. See Log-Reading Workflow below. |
| **Benchmark** | `cargo bench -p <crate>` | Wall time, for a quick look. `cargo xtask bench check` holds instruction counts once `xtask.toml` has a `[bench]` table. |
| **Constants file** | `crates/<crate>/src/constants.rs` | All magic numbers and tuning parameters, one module per crate. |
| **Test fixtures** | `crates/<crate>/tests/fixtures/` | Shared setup lives in a test-support module of the crate. |
| **Source extension** | `.rs` | Conventions: `docs/rust.md`. |

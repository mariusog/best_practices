# Rust in this repository

The conventions the Rust crates hold. The lints, the size limits and the ratchets enforce most of them; this page
says what they are and why, so the fix is the code and not the rule. Commands run from any directory.

## Where things are

| Path | Holds |
|------|-------|
| `Cargo.toml` | The workspace: members, shared dependency versions, and the lints every crate takes |
| `crates/<name>/` | One crate each |
| `crates/xtask/` | The repository's own tooling: `cargo xtask <command>` |
| `xtask.toml` | What that tooling needs to know about this repository: report paths and the required checks |
| `clippy.toml`, `rustfmt.toml`, `deny.toml` | Lint thresholds, formatting, and what a dependency must be |
| `coverage_baseline.json`, `test_baseline.json` | What the ratchets hold (`docs/ratchets.md`) |
| `config/rules.toml` | What `cargo xtask rules-guard` lets no pull request loosen |

A new crate goes in `crates/<name>/`, takes its version, edition and lints from the workspace
(`version.workspace = true`, `[lints] workspace = true`) and its dependencies as `name.workspace = true`.

## Commands

| To | Run |
|----|-----|
| Format | `cargo fmt --all` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Check file and block sizes | `cargo xtask limits` |
| Test | `cargo test --workspace` (one crate: `-p <crate>`; one test: `cargo test -p <crate> name_of_test`) |
| Test as CI does, with coverage | `cargo llvm-cov nextest --workspace --profile ci --json --summary-only --output-path tmp/coverage_rust.json` |
| Scan dependencies | `cargo audit --deny warnings`, `cargo deny check` |
| Run everything CI requires | `bin/ci` |
| See every tooling command | `cargo xtask help` |

## Conventions

**Errors.** A library returns `Result` with an error type of its own: an enum with one variant per thing the caller
can tell apart, or one struct when callers only report it. A binary has one error type at its edge and turns it
into an exit code in `main`. No `unwrap`, `expect`, `todo!` or `unimplemented!` outside tests: clippy refuses them.
Where a missing value is a bug in this code and not an input, say so with
`#[expect(clippy::expect_used, reason = "...")]` on that one function.

**Suppressions.** Only `#[expect(lint, reason = "...")]`, never `#[allow]`. `expect` fails once the lint no longer
fires, so a suppression cannot outlive its cause. The rules guard counts them: adding one needs a person's
`rules-change` label, so fix the code first.

**Output.** No `println!`, `eprintln!` or `dbg!` outside tests. A command-line tool writes through one function
(`say` and `report` in `crates/xtask`). A server logs through `tracing`, and so does a library crate that has
something to say: the binary decides where it goes.

**Constants.** No number with a meaning sits in logic. Each crate keeps its tuning values in one module
(`src/constants.rs`), or beside the only code that uses them as a named `const` with a doc comment.

**Determinism.** A crate that must replay from a seed is named in `deterministic_crates` in `xtask.toml` and has a
`clippy.toml` of its own that starts with the root file and refuses the clock, `HashMap` and `HashSet`, saying what
to use instead:

```toml
disallowed-methods = [
    { path = "std::time::Instant::now", reason = "take the time as an argument" },
    { path = "std::time::SystemTime::now", reason = "take the time as an argument" },
    { path = "std::collections::hash_map::RandomState::new", reason = "use BTreeMap or BTreeSet" },
]
disallowed-types = [
    { path = "std::collections::HashMap", reason = "use BTreeMap: its order is the same on every run" },
    { path = "std::collections::HashSet", reason = "use BTreeSet: its order is the same on every run" },
    { path = "std::time::Instant", reason = "take the time as an argument" },
    { path = "std::time::SystemTime", reason = "take the time as an argument" },
]
```

Such code takes time as an argument and randomness from a generator made from a seed, and the seed is logged with
every run. Code that needs the clock lives in another crate. A test in `crates/xtask` holds the list to the files.

**State.** Hold a collection of things in one `Vec` and refer to them by index or id, not by shared mutable
references: no `Rc<RefCell<...>>` in domain state. A function that changes two of them takes the slice and two
indices.

**Bounded work.** Every search and loop over state has a limit it cannot pass (`max_steps`, a round cap).

**Size.** 300 lines a file, 200 an `impl`, `trait` or inline module, 30 a function. When a source file's tests
would take it past 300, they move to `<name>_tests.rs` beside it:

```rust
#[cfg(test)]
#[path = "ci_tests.rs"]
mod tests;
```

**Tests.** Every `pub` function has a test. A test's name is a sentence about behaviour in snake_case:
`a_file_at_the_limit_passes_and_one_over_fails`, not `test_limits_1`. Arrange, act, assert; one behaviour a test;
no shared state between tests; a fixed seed wherever there is randomness. A test never gets `#[ignore]` to reach
green: the test ratchet counts passing tests and fails.

**Dependencies.** A new crate is a decision: prefer the standard library, then a crate already in `Cargo.lock`.
Versions are set once, in `[workspace.dependencies]`. `cargo deny check` refuses a licence outside `deny.toml`'s
list, a git source and any advisory. A licence is added to the list only after reading it.

## Gotchas already met

- **A root `.gitignore` with `bin/`** hides a crate's `src/bin/`. `!crates/*/src/bin/` un-ignores it. If
  `git status` does not show a new binary's source, this is why.
- **rustfmt can push code over a limit.** A 29-line function whose call rustfmt wraps onto three lines is 31. Run
  `cargo fmt --all` before clippy and `cargo xtask limits`, not after.
- **clippy reads only the nearest `clippy.toml`.** A crate with its own must repeat the root file's settings; a
  test in `crates/xtask` fails when it stops doing so.
- **A narrowed coverage or test run overwrites what the ratchets read.** Run the full suites (`bin/ci`) before
  `cargo xtask coverage check` or `cargo xtask test-ratchet`.
- **A CI that clones anew rebuilds everything, even with `target/` kept**: every file is newer than the last
  build. On a runner that keeps a build folder between runs, run `cargo xtask keep-times <folder>/times` after
  the checkout: a file whose content the last run saw gets the time that run saw, and only what changed is rebuilt.
- **A report another step reads must not move with `CARGO_TARGET_DIR`.** nextest's goes to `target/nextest`
  through `.config/nextest.toml`, the coverage summary to `tmp/coverage_rust.json`. To test such a step as a CI
  that builds elsewhere runs it, set `CARGO_TARGET_DIR` to another folder locally.
- **`git add` of a path that is ignored fails but still stages the others**, so the next commit takes more than
  you meant. Check `git status` after an add that printed an error.
- **The workspace's coverage includes `crates/xtask`.** A new crate with little code and untested lines moves the
  percentage a long way: write the tests with the code.

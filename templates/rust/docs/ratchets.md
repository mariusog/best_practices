# The ratchets

A ratchet turns one way. Each one here holds something the project has already achieved, so that a change made in a
hurry, by a person or an agent, cannot quietly give it back. CI runs all of them in its `CI` job
(`[ci]` in `xtask.toml` is the list; `bin/ci` runs the same locally).

| Ratchet | Holds | Baseline | Command |
|---------|-------|----------|---------|
| Coverage | Line coverage never drops, and never goes under 95% | `coverage_baseline.json` | `cargo xtask coverage check` |
| Tests | The number of passing tests in each suite never drops | `test_baseline.json` | `cargo xtask test-ratchet` |
| Performance | The benchmarks never count more instructions (once the repository has some) | `bench_baseline.json` | `cargo xtask bench check` |
| Rules | None of the above, and no lint or size limit, is loosened without a person saying so | `config/rules.toml` | `cargo xtask rules-guard` |

## The coverage ratchet

`cargo xtask coverage check` blends its parts into one percentage, weighted by size. A Rust-only repository has
one part: line coverage over the whole workspace, `xtask` included (`tmp/coverage_rust.json`, from
`cargo llvm-cov`). It fails when that is under `coverage_baseline.json`, even by 0.01, or under the floor of 95, and
names the part that fell. Where each report is comes from `[coverage]` in `xtask.toml` (`js` takes Vitest's
json-summary, `go` a Go cover profile); a part the baseline records must still be measured.

- Run the suites in full with coverage first (`bin/ci` does). A narrowed run overwrites the files the ratchet reads.
- After a green run that raised coverage, `cargo xtask coverage update` raises the baseline; commit it
  with the tests.

## The test ratchet

Coverage says the code is still exercised. It does not notice a test that was deleted while another test still
touches the same lines, a test marked `#[ignore]`, or a file left out of the run. The test ratchet counts the tests
that passed in each suite and fails when a suite has fewer than `test_baseline.json` records.

| Suite | Counted from | Written by |
|-------|--------------|------------|
| `rust` | `target/nextest/ci/junit*.xml` | `cargo llvm-cov nextest --workspace --profile ci` |
| `js` | Vitest's JSON report | `--reporter=json --outputFile.json=...` |
| `python` | JUnit files | pytest's `--junitxml` |
| `go` | `gotestsum --jsonfile` files: tests and subtests that passed in any of the runs | `gotestsum` |

Where the reports are comes from `[tests]` in `xtask.toml`; a suite the baseline records must still be counted.
The counts come from each runner's own report, never from console text. A suite with no report fails the check: a
suite left out of the run must not pass.

- A failing test is fixed, or the code is. It is never deleted, skipped or ignored to get to green.
- After a green run that added tests, `cargo xtask test-ratchet update` raises the baseline; commit it with the
  tests. It never lowers a number.
- Removing a feature removes its tests: lower the number by hand in the same pull request and say why in it.
- Run every suite in full before the check locally (`bin/ci` does). The reports are whatever the last run wrote, so
  the count after a partial run is not this change's.

## The performance ratchet

Wall time on a shared runner is noise; the number of instructions one seeded run executes is the same every time,
so `cargo xtask bench check` counts those, with valgrind's callgrind. It is off until `xtask.toml` has a `[bench]`
table: the Cargo package and bench target that play one named benchmark per run (`<binary> --instructions <name>`),
the source file that names them, and the names as `bench_baseline.json` has them.

The check fails when a benchmark counts more than 1% over `bench_baseline.json` and names it. The 1% is room for
another machine, not for slower code. `cargo xtask bench update` lowers the baseline after a gain and never raises
it. When the first benchmark lands, add a "Check the performance ratchet" step to `[ci]` and the workflow, and one
`[[numbers]]` rule per benchmark to `config/rules.toml`.

## The rules guard

`cargo xtask rules-guard` compares a pull request with its base and fails when a guarded number moved the wrong way
(a baseline down, a size limit up), when something that may not grow grew (lint suppressions, lints switched off,
workflow steps allowed to fail), or when an entry disappeared (a required check, a CI step, a lint that fails the
build). `config/rules.toml` is the list, and the list that judges a pull request is the one already merged:
removing a rule does not switch it off for the pull request that removes it, and a new rule starts with the next.

A rule sometimes has to change. Then a person adds the `rules-change` label to the pull request and the guard lets
it through, still printing what was loosened. The label is the person's decision, not the agent's: an agent that
hits the guard fixes the code, or stops and says which rule it thinks is wrong and why.

Locally it compares the working tree with `origin/main`; `RULES_BASE=<commit>` names another base. Fetch main
first, or it judges against an old one. A file not yet added to git counts as part of the working tree. A
repository that has no `origin` yet has nothing merged, so nothing is guarded until its first push.

## Adding a ratchet

When the project gains something worth holding (a bundle size, a recorded run), give it the same shape: a number
or a file committed to the repository, a command that fails when the change goes the wrong way and says what to do
instead, a step in `[ci]` of `xtask.toml` and in `.github/workflows/ci.yml` under one name, and an entry in
`config/rules.toml` so the baseline itself is guarded.

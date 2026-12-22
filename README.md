# Best Practices

A reusable template for bootstrapping projects with AI-agent-friendly tooling, structured workflows, and quality gates.

**Repo:** `https://github.com/mariusog/best_practices`

## Getting Started

### New project

Open Claude Code and paste:

```
Clone https://github.com/mariusog/best_practices and use it to bootstrap
a new project for me. Ask me about what I'm building, my preferred
language/stack, and where to put it -- then set everything up.
```

### Existing project

Open Claude Code in your project directory and paste:

```
Review the best_practices template at https://github.com/mariusog/best_practices
and help me integrate what's useful into this project. Look at the CLAUDE.md,
agents, skills, CI workflow, hooks, and gitignore. Ask me what I want to
adopt -- then adapt it to fit our existing structure and conventions.
```

The agents will prompt for any remaining project-specific details on first use.

## What's Inside

### Project Instructions (`CLAUDE.md`)

The main configuration file. Contains a **Project Tooling** table (swap commands per language), AI agent ground rules, code quality standards (SOLID, size limits, no magic numbers), testing standards, three-tier logging architecture, multi-agent coordination protocol, git conventions, and a **Skill Selection Guide** decision tree that maps tasks to the right skill.

### Agents (`.claude/agents/`)

Five agents designed to run as an autonomous parallel team:

| Agent | Role | Runs |
|-------|------|------|
| `lead-agent` | Coordination, architecture, strategic planning, quality gates | First — plans tasks, then launches others |
| `core-agent` | Algorithms, data structures, performance | In parallel after lead |
| `feature-agent` | Business logic, decision workflows | In parallel after lead |
| `qa-agent` | Testing, auditing, security enforcement | In parallel after lead (proactive review) |
| `researcher-agent` | Domain research, external references, technique evaluation | On demand |

**How to use the agents:**

For a single task, just ask Claude -- it will pick the right approach without needing agents.

For larger work that benefits from parallelism, start the lead-agent:

```
Run as the lead-agent. The goal is: [describe the work].
```

The lead-agent will diagnose the codebase, create tasks in `TASKS.md`, write per-agent plan files (`TASKS-core.md`, `TASKS-feature.md`, `TASKS-qa.md`), then spawn core/feature/qa as parallel worktree subagents. Each agent works in an isolated copy of the repo on its own branch. When agents complete, the lead reviews their results, merges passing branches, and iterates.

You can also invoke agents individually:

```
Run as the qa-agent. Audit src/handlers/ for test coverage gaps.
Run as the researcher-agent. What's the best approach for caching API responses?
```

**Agent roles**: best_practices is the single source of truth for every shared role. A project doesn't commit them: its `.claude/hooks/sync-agents.sh` composes them from best_practices main when the devcontainer is created and at the start of every Claude Code session, so a role change here reaches every project without a PR. Its specifics for each role (owned files, product context) go in `.claude/agent-context/<role>.md`: `bin/sync-agents` appends that file to the role, and any frontmatter in it (such as a project-specific `description`) replaces the role's. The project's CI runs `.claude/hooks/sync-agents.sh --strict`, which fails on a context file that can't be composed. A project can add agents of its own under new names.

**Coordination model**: Agents communicate in writing, somewhere traceable: every assignment, result and blocker is recorded where the team and the humans can find it later. The task files above are the default, but GitHub issues and PR comments, a shared agent channel or any other written, attributable medium works. Each agent works from its own plan record, and agents that hit blockers mark them as `BLOCKED` there. The lead triages blockers, resolves them, and re-spawns agents as needed.

### Skills (`.claude/skills/`) — 33 total

| Category | Skills |
|----------|--------|
| Code quality | `tdd-cycle`, `code-review`, `refactor`, `lint` |
| Architecture | `project-architecture`, `improve-codebase-architecture`, `data-pipeline`, `caching-strategies`, `error-handling`, `performance-optimization` |
| Testing | `test-coverage`, `integration-testing`, `browser-testing`, `reproducibility` |
| Debugging | `debugging`, `debug-visualization`, `logging-observability`, `fix-flaky-spec` |
| Planning | `write-a-prd`, `prd-to-plan`, `prd-to-issues`, `grill-me` |
| Orchestration | `preferred-workflow` |
| Shipping | `security-scan`, `open-source-audit`, `production-quality`, `pr-workflow`, `dependency-management`, `update-documentation`, `readme-standards` |
| Product/Design | `product-review`, `ui-design` |
| Meta | `skill-creator` |

See the **Skill Selection Guide** in `CLAUDE.md` for when to use each skill.

### Templates (`templates/`)

| File | Purpose |
|------|---------|
| `pyproject.toml` | Python config (ruff, mypy, pytest) |
| `conftest.py` | Shared test fixtures and factories |
| `constants.py` | Named constants and tuning parameters |
| `.gitignore` | Multi-language gitignore |
| `TASKS.md` | Master task board (lead-agent owned) |
| `TASKS-agent.md` | Per-agent plan file template (one per agent) |
| `.claude/settings.json` | Claude Code hook configuration |
| `.claude/hooks/` | Pre-commit test gate and post-edit linter |
| `.github/workflows/ci.yml` | GitHub Actions CI pipeline |
| `.devcontainer/` | Devcontainer (see below) |
| `rust/` | The Rust profile (see below) |

### Rust profile (`templates/rust/`)

`./bootstrap.sh <dir> --lang rust` lays down a Cargo workspace in which `bin/ci` passes from the first minute, and replaces the Project Tooling table of the copied `CLAUDE.md` with the Rust commands (`tooling.md`).

| File | Purpose |
|------|---------|
| `Cargo.toml`, `clippy.toml`, `rustfmt.toml` | The workspace and its lints: `unsafe` forbidden, no `unwrap`, `expect` or printing outside tests, the 30-line function limit, suppressions only as `#[expect(lint, reason)]` |
| `rust-toolchain.toml`, `Cargo.lock` | One pinned toolchain and one lock file; every check runs `--locked` |
| `deny.toml`, `.github/dependabot.yml` | Crates from crates.io only, licences from an allow-list, no advisory; grouped weekly updates |
| `crates/xtask/` | The repository's own tooling, `cargo xtask <command>`: `ci` (the one list of required checks), `limits` (300 lines a file, 200 a block), `coverage` and `test-ratchet` (the baselines only rise), `rules-guard` (no rule is loosened without a person's label), `bench` (instruction counts), `keep-times` (after a fresh clone, cargo rebuilds only what changed) |
| `xtask.toml`, `config/rules.toml` | What that tooling knows about the repository, and what it guards. The only two files that differ from one repository to the next |
| `crates/app/` | A first crate with a constants module and one tested function: rename it |
| `bin/ci`, `.github/workflows/ci.yml` | The same checks locally and in CI; a test fails when a step is in one and not the other |
| `.claude/hooks/` | After an edit: rustfmt, then clippy for the crate. Before a commit: the touched crates' tests and the size limits |
| `.devcontainer/` | Rust at the pinned version and the pinned tools `bin/ci` runs |
| `docs/rust.md`, `docs/ratchets.md`, `docs/upstream.md` | The conventions, what each ratchet holds, and how a later fix to this profile reaches a repository that already has it |

`crates/xtask` names no repository, so a repository's copy stays byte for byte the profile's. A fix made in one repository comes back here as a pull request and reaches the others by the copy `docs/upstream.md` describes.

### Devcontainer (`templates/.devcontainer/`)

Devcontainers give you a reproducible development environment that works identically for every contributor -- no "works on my machine" issues. This is especially valuable when working with AI coding agents:

- **Consistent tooling** -- The agent gets the exact same environment every time: right language version, right dependencies, right CLI tools. No debugging environment drift.
- **Safe sandbox** -- Agents can install packages, run tests, and execute code inside the container without affecting your host machine.
- **Zero setup** -- New contributors (human or AI) go from `git clone` to a working environment in one step. No setup guides, no missing dependencies.
- **Works everywhere** -- GitHub Codespaces, VS Code Dev Containers, and any tool that supports the [devcontainer spec](https://containers.dev/).

The template includes Claude Code, GitHub CLI, and Node LTS pre-installed. It defaults to Python 3.12 -- **adjust for your stack:**

- **Python project:** Works as-is. Change the Python version if needed.
- **TypeScript/Node project:** Remove the Python feature, keep Node. Add your package manager.
- **Go/Rust/other:** Replace the Python feature with the appropriate [devcontainer feature](https://containers.dev/features). Remove the Python-specific VS Code extensions.

The Node version is pinned to `"lts"` because the devcontainer feature defaults to Node 18 (EOL), which can cause compatibility issues with Claude Code and other modern tooling.

### Bootstrap Script (`bootstrap.sh`)

Copies the full structure into a new project directory, creates `src/`, `tests/`, `logs/`, `docs/` (for Rust: the profile's workspace under `crates/`), sets up language-specific config, and initializes git. Merges safely into existing directories without overwriting files.

## Quick Start

```bash
./bootstrap.sh /path/to/new-project --lang python
```

Supported languages: `python`, `typescript`, `go`, `rust`, `ruby`. Python and Rust come with full templates; for Rust, run `bin/ci` in the new repository to see every required check pass.

### Manual Setup

1. Copy `.claude/` and `CLAUDE.md` into your project root
2. Update the **Project Tooling** table in `CLAUDE.md` for your language
3. Copy the templates you need from `templates/`
4. Update the **File Ownership** table with your file paths

See the Bootstrapping section at the bottom of `CLAUDE.md` for full details.

## Testing Your Setup

The test suite has two tiers:

**Static tests** (instant, no dependencies) -- verify file structure, valid configs, frontmatter, cross-references between CLAUDE.md and actual files on disk. The Rust profile's tests also bootstrap a repository and, where cargo and the profile's tools are installed, run its `bin/ci` (under a minute); without them that one run is skipped.

**Behavioral tests** (~2 min each, requires Claude CLI) -- send prompts to Claude and assert on the output. Verify that agents understand their workflow and skills are interpreted correctly.

```bash
# Run everything (static + behavioral)
bash tests/run_all.sh

# Run static only (CI, no Claude CLI needed)
bash tests/run_all.sh --static

# Run behavioral only
bash tests/behavioral/run-all.sh
```

```
tests/
  run_all.sh                          # Top-level runner
  static/                             # No dependencies, runs instantly
    agents/                           # Agent files exist, have required sections
    skills/                           # SKILL.md files exist, valid frontmatter
    templates/                        # Config files parseable, hooks executable
    cross-references/                 # CLAUDE.md references match files on disk
  behavioral/                         # Requires Claude CLI
    test-helpers.sh                   # Assertion library (assert_contains, assert_order)
    prompts/                          # Test prompts (one per test)
    agents/                           # Agent understanding tests
    skills/                           # Skill understanding tests
```

The behavioral tests work by sending a prompt like "explain your workflow step by step" and asserting the response mentions key concepts in the right order. They verify Claude reads and understands the agent/skill instructions -- not that it can execute a full workflow.

Add your own tests after customizing agents or creating project-specific skills.

## Design Principles

- **Language-neutral**: Principles are universal. The Tooling table is the only place to change for a new language.
- **AI-agent-friendly**: Token-efficient log formats (CSV over JSON lines), bounded command output, text-only visualization, three-tier log architecture (summary first, drill down on demand).
- **Reproducible**: All randomized code requires seeds. Benchmarks use fixed seed lists. Same seeds = same results.
- **Quality-gated**: Hooks block commits if tests fail. CI mirrors local checks. Every public method must have a test.
- **Multi-agent safe**: Per-agent plan records eliminate contention, and all communication is written and traceable. File ownership prevents conflicts. Lead-agent orchestrates quality gates and merges.

## Related Projects

- **[autoresearch](https://github.com/karpathy/autoresearch)** -- Autonomous ML research agent by Andrej Karpathy. Iterates on training code in a constrained loop: modify `train.py`, run a time-boxed experiment, evaluate metrics, accept or discard. Uses a `program.md` file to steer agent strategy -- a pattern similar to our agent .md files. Worth studying if you want to extend the researcher-agent into autonomous experimentation.
- **[mattpocock/skills](https://github.com/mattpocock/skills)** -- Matt Pocock's collection of Claude skills for engineering, design, and writing. The `improve-codebase-architecture` skill in this repo is adapted from the [version there](https://github.com/mattpocock/skills/tree/main/skills/engineering/improve-codebase-architecture), with its `LANGUAGE.md` glossary kept as a bundled reference. Worth browsing for additional skills to port.

## License

Unlicensed. Use freely.

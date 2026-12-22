#!/usr/bin/env bash
set -euo pipefail

# Bootstrap a new project from the best_practices template.
# Usage: ./bootstrap.sh <target-directory> [--lang python|typescript|go|rust|ruby]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_LANG="python"  # default

usage() {
    echo "Usage: $0 <target-directory> [--lang python|typescript|go|rust|ruby]"
    echo ""
    echo "Sets up a new project with best-practices structure:"
    echo "  - .claude/ directory (skills, plus agent roles composed from best_practices main at each session start)"
    echo "  - CLAUDE.md (project instructions)"
    echo "  - TASKS.md (task tracking)"
    echo "  - .gitignore"
    echo "  - Language-specific config (if available)"
    echo "  - Directory structure (src/, tests/, logs/, docs/)"
    echo ""
    echo "Options:"
    echo "  --lang    Language/stack (default: python)"
    echo "            Supported: python, typescript, go, rust, ruby"
    exit 1
}

# Parse arguments
if [[ $# -lt 1 ]]; then
    usage
fi

TARGET="$1"
shift

while [[ $# -gt 0 ]]; do
    case "$1" in
        --lang)
            if [[ $# -lt 2 ]]; then
                echo "Error: --lang requires a value"
                usage
            fi
            PROJECT_LANG="$2"
            shift 2
            ;;
        -h|--help)
            usage
            ;;
        *)
            echo "Unknown option: $1"
            usage
            ;;
    esac
done

# Validate language
case "$PROJECT_LANG" in
    python|typescript|go|rust|ruby) ;;
    *)
        echo "Error: Unsupported language '$PROJECT_LANG'. Use: python, typescript, go, rust, ruby"
        exit 1
        ;;
esac

# Create target directory
if [[ -d "$TARGET" ]]; then
    echo "Warning: $TARGET already exists. Files will be copied into it (existing files preserved)."
    read -p "Continue? [y/N] " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        exit 0
    fi
fi

mkdir -p "$TARGET"
TARGET="$(cd "$TARGET" && pwd)"

echo "Bootstrapping project in: $TARGET"
echo "Language: $PROJECT_LANG"
echo ""

# 1. Copy .claude/ skills and sync the shared agent roles
echo "[1/7] Copying .claude/ skills and syncing agent roles..."
if [[ -d "$TARGET/.claude" ]]; then
    # Merge into existing .claude/ without overwriting files
    find "$SCRIPT_DIR/.claude" -type f -not -path "$SCRIPT_DIR/.claude/agents/*" -print0 | while IFS= read -r -d '' src; do
        rel="${src#"$SCRIPT_DIR/"}"
        dest="$TARGET/$rel"
        if [[ ! -f "$dest" ]]; then
            mkdir -p "$(dirname "$dest")"
            cp "$src" "$dest"
        fi
    done
else
    mkdir -p "$TARGET/.claude"
    find "$SCRIPT_DIR/.claude" -mindepth 1 -maxdepth 1 -not -name agents -exec cp -r {} "$TARGET/.claude/" \;
fi
# Roles are synced, never copied for editing; project specifics go in .claude/agent-context/
"$SCRIPT_DIR/bin/sync-agents" "$TARGET" --track
mkdir -p "$TARGET/.claude/agent-context"

# 2. Copy CLAUDE.md
echo "[2/7] Copying CLAUDE.md..."
CLAUDE_MD_COPIED=false
if [[ ! -f "$TARGET/CLAUDE.md" ]]; then
    cp "$SCRIPT_DIR/CLAUDE.md" "$TARGET/CLAUDE.md"
    CLAUDE_MD_COPIED=true
else
    echo "  CLAUDE.md already exists, skipping (update manually if needed)"
fi

# 3. Copy templates
echo "[3/7] Copying templates..."
# A profile's own workflow and hooks go in first, so the generic ones below (copied no-clobber) leave them alone.
if [[ "$PROJECT_LANG" == "rust" ]]; then
    (cd "$SCRIPT_DIR/templates/rust" && find . -type f -not -name tooling.md -print0) |
        while IFS= read -r -d '' rel; do
            mkdir -p "$TARGET/$(dirname "$rel")"
            cp -n "$SCRIPT_DIR/templates/rust/$rel" "$TARGET/$rel" 2>/dev/null || true
        done
    chmod +x "$TARGET/bin/ci" "$TARGET/.devcontainer/post-create.sh"
fi
cp -n "$SCRIPT_DIR/templates/.gitignore" "$TARGET/.gitignore" 2>/dev/null || true
cp -n "$SCRIPT_DIR/templates/TASKS.md" "$TARGET/TASKS.md" 2>/dev/null || true
# Copy per-agent plan file templates (no-clobber: skip if already exists)
for agent in core feature qa; do
    if [[ ! -f "$TARGET/TASKS-${agent}.md" ]]; then
        sed "s/<agent-name>/${agent}-agent/g; s/<agent>/${agent}/g" \
            "$SCRIPT_DIR/templates/TASKS-agent.md" > "$TARGET/TASKS-${agent}.md" 2>/dev/null || true
    fi
done

# Copy CI pipeline
mkdir -p "$TARGET/.github/workflows"
cp -n "$SCRIPT_DIR/templates/.github/workflows/ci.yml" "$TARGET/.github/workflows/ci.yml" 2>/dev/null || true

# Copy Claude Code hooks
mkdir -p "$TARGET/.claude/hooks"
cp -n "$SCRIPT_DIR/templates/.claude/settings.json" "$TARGET/.claude/settings.json" 2>/dev/null || true
cp -n "$SCRIPT_DIR/templates/.claude/hooks/"* "$TARGET/.claude/hooks/" 2>/dev/null || true
chmod +x "$TARGET/.claude/hooks/"*.sh 2>/dev/null || true

# 4. Create directory structure
echo "[4/7] Creating directory structure..."
if [[ "$PROJECT_LANG" == "rust" ]]; then
    # Source and tests live in crates/<name>/; tmp/ takes the reports the ratchets read.
    mkdir -p "$TARGET/logs" "$TARGET/docs" "$TARGET/tmp"
else
    mkdir -p "$TARGET/src" "$TARGET/tests" "$TARGET/logs" "$TARGET/docs"
fi

# 5. Language-specific setup
echo "[5/7] Setting up $PROJECT_LANG config..."
case "$PROJECT_LANG" in
    python)
        cp -n "$SCRIPT_DIR/templates/pyproject.toml" "$TARGET/pyproject.toml" 2>/dev/null || true
        cp -n "$SCRIPT_DIR/templates/conftest.py" "$TARGET/tests/conftest.py" 2>/dev/null || true
        cp -n "$SCRIPT_DIR/templates/constants.py" "$TARGET/src/constants.py" 2>/dev/null || true
        # Create __init__.py files
        touch "$TARGET/src/__init__.py"
        touch "$TARGET/tests/__init__.py"
        echo "  Copied: pyproject.toml, tests/conftest.py, src/constants.py"
        echo "  Created: src/__init__.py, tests/__init__.py"
        ;;
    typescript)
        echo "  Note: No TypeScript templates yet. Create package.json, tsconfig.json manually."
        echo "  Update the Project Tooling table in CLAUDE.md for TypeScript commands."
        ;;
    go)
        echo "  Note: No Go templates yet. Run 'go mod init <module>' manually."
        echo "  Update the Project Tooling table in CLAUDE.md for Go commands."
        ;;
    rust)
        # The Rust rows replace the Python ones in a CLAUDE.md this run copied; one that was already there is left alone.
        if [[ "$CLAUDE_MD_COPIED" == true ]]; then
            awk -v rows="$SCRIPT_DIR/templates/rust/tooling.md" '
                /^\| Tool \| Command \| Notes \|/ && !swapped {
                    while ((getline line < rows) > 0) print line
                    swapped = 1; in_table = 1; next
                }
                in_table && /^\|/ { next }
                { in_table = 0; print }
            ' "$TARGET/CLAUDE.md" > "$TARGET/CLAUDE.md.new" && mv "$TARGET/CLAUDE.md.new" "$TARGET/CLAUDE.md"
            echo "  CLAUDE.md: the Project Tooling table holds the Rust commands"
        else
            echo "  CLAUDE.md was already there: take the Rust rows from templates/rust/tooling.md by hand"
        fi
        echo "  Copied: the Cargo workspace with its lints, crates/xtask, crates/app, xtask.toml, config/rules.toml,"
        echo "          the baselines, bin/ci, the CI workflow, Dependabot, the hooks, the devcontainer and docs/"
        echo "  bin/ci runs every required check; it needs the tools .devcontainer/post-create.sh installs."
        ;;
    ruby)
        # Rails-style directory structure
        mkdir -p "$TARGET/app/models" "$TARGET/app/controllers" "$TARGET/app/services"
        mkdir -p "$TARGET/config" "$TARGET/db" "$TARGET/lib"
        mkdir -p "$TARGET/spec/models" "$TARGET/spec/controllers" "$TARGET/spec/services"
        mkdir -p "$TARGET/spec/support" "$TARGET/spec/factories"
        echo "  Created: app/{models,controllers,services}, config/, db/, lib/"
        echo "  Created: spec/{models,controllers,services,support,factories}"
        echo "  Update the Project Tooling table in CLAUDE.md for Ruby commands."
        ;;
esac

# 6. Initialize git if not already a repo
echo "[6/7] Checking git..."
if [[ ! -d "$TARGET/.git" ]]; then
    cd "$TARGET"
    git init -q
    echo "  Initialized git repository"
else
    echo "  Git repository already exists"
fi

# 7. Summary
echo "[7/7] Done!"
echo ""
echo "Project structure:"
echo "  $TARGET/"
echo "  +-- .claude/           # Agents, skills, hooks"
if [[ "$PROJECT_LANG" == "rust" ]]; then
    echo "  +-- crates/            # app (the first crate: rename it) and xtask (the repository's tooling)"
    echo "  +-- xtask.toml         # What the tooling knows about this repository: reports and required checks"
    echo "  +-- config/rules.toml  # What no pull request may loosen"
    echo "  +-- bin/ci             # Runs every required check"
else
    echo "  +-- src/               # Source code"
    echo "  +-- tests/             # Test files"
fi
echo "  +-- logs/              # Runtime logs (gitignored)"
echo "  +-- docs/              # Generated reports"
echo "  +-- CLAUDE.md          # Project instructions"
echo "  +-- TASKS.md           # Task tracking board"
echo "  +-- .gitignore"
case "$PROJECT_LANG" in
    python)
        echo "  +-- pyproject.toml     # Python config (ruff, mypy, pytest)"
        ;;
    ruby)
        echo "  +-- app/               # Application code (models, controllers, services)"
        echo "  +-- config/            # Configuration files"
        echo "  +-- db/                # Database migrations and schema"
        echo "  +-- lib/               # Library code"
        echo "  +-- spec/              # RSpec test files"
        ;;
esac
echo ""
echo "Next steps:"
echo "  1. cd $TARGET"
STEP=2
if [[ "$PROJECT_LANG" == "rust" ]]; then
    echo "  $STEP. Rename crates/app, then run bin/ci (docs/rust.md and docs/ratchets.md say what it holds)"
    STEP=$((STEP + 1))
elif [[ "$PROJECT_LANG" != "python" ]]; then
    echo "  $STEP. Update the Project Tooling table in CLAUDE.md for $PROJECT_LANG"
    STEP=$((STEP + 1))
fi
echo "  $STEP. Update the File Ownership table in CLAUDE.md with your file paths"
STEP=$((STEP + 1))
echo "  $STEP. Start working -- agents will read CLAUDE.md and TASKS.md automatically"

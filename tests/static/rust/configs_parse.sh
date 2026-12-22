#!/usr/bin/env bash
# Every config file of the Rust profile parses.
ROOT="${1:-.}"
python3 - "$ROOT/templates/rust" <<'PY'
import json, pathlib, re, sys, tomllib

root = pathlib.Path(sys.argv[1])
status = 0
for path in sorted(p for p in root.rglob("*.toml") if "target" not in p.parts):
    try:
        tomllib.loads(path.read_text())
    except tomllib.TOMLDecodeError as error:
        print(f"{path.relative_to(root)}: invalid TOML: {error}")
        status = 1
for name in ("coverage_baseline.json", "test_baseline.json"):
    try:
        json.loads((root / name).read_text())
    except ValueError as error:
        print(f"{name}: invalid JSON: {error}")
        status = 1
try:
    text = (root / ".devcontainer/devcontainer.json").read_text()
    json.loads(re.sub(r"^\s*//.*$", "", text, flags=re.MULTILINE))
except ValueError as error:
    print(f"devcontainer.json: invalid JSON: {error}")
    status = 1
try:
    import yaml
    for name in (".github/workflows/ci.yml", ".github/dependabot.yml"):
        yaml.safe_load((root / name).read_text())
except ImportError:
    pass
except yaml.YAMLError as error:
    print(f"invalid YAML: {error}")
    status = 1
sys.exit(status)
PY

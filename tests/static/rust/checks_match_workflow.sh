#!/usr/bin/env bash
# The required checks in xtask.toml are the steps of the workflow's job, in the same order, and every other
# step is listed as not a check. crates/xtask tests the same in a bootstrapped repository; this needs no cargo.
ROOT="${1:-.}"
python3 - "$ROOT/templates/rust" <<'PY'
import pathlib, re, sys, tomllib

root = pathlib.Path(sys.argv[1])
ci = tomllib.loads((root / "xtask.toml").read_text())["ci"]
checks = [step["name"] for step in ci["step"]]
others = set(ci["skipped_locally"]) | set(ci["workflow_only"])
workflow = (root / ".github/workflows/ci.yml").read_text()
steps = [name.strip('"') for name in re.findall(r"^      - name: (.+)$", workflow, flags=re.MULTILINE)]
status = 0
if f"\n  {ci['job']}:\n" not in workflow:
    print(f"ci.yml has no job {ci['job']}")
    status = 1
for name in checks:
    if name not in steps:
        print(f"in xtask.toml but not in ci.yml: {name}")
        status = 1
for name in steps:
    if name not in checks and name not in others:
        print(f"in ci.yml but not in xtask.toml: {name}")
        status = 1
for name in sorted(others):
    if name not in steps:
        print(f"listed as a workflow step but not in ci.yml: {name}")
        status = 1
if [name for name in steps if name in checks] != checks:
    print("the checks are not in the workflow's order")
    status = 1
for step in ci["step"]:
    if "|" in step["command"].replace("||", ""):
        print(f"{step['name']}: a pipe hides the exit code")
        status = 1
sys.exit(status)
PY

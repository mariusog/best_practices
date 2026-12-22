#!/usr/bin/env bash
# One toolchain and one version of each tool: rust-toolchain.toml, the workflow and the devcontainer agree.
ROOT="${1:-.}"
T="$ROOT/templates/rust"
status=0
channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$T/rust-toolchain.toml")
if [ -z "$channel" ]; then
    echo "rust-toolchain.toml pins no channel"
    exit 1
fi
grep -q "dtolnay/rust-toolchain@$channel\$" "$T/.github/workflows/ci.yml" || { echo "ci.yml does not set up Rust $channel"; status=1; }
grep -q "\"version\": \"$channel\"" "$T/.devcontainer/devcontainer.json" || { echo "devcontainer.json does not install Rust $channel"; status=1; }
tools=$(sed -n 's/^ *tool: //p' "$T/.github/workflows/ci.yml")
while IFS='=' read -r name version; do
    tool=$(printf '%s' "${name%_VERSION}" | tr 'A-Z_' 'a-z-')
    case ",$tools," in
        *",$tool@$version,"*) ;;
        *) echo "post-create.sh has $tool $version; ci.yml installs: $tools"; status=1 ;;
    esac
done < <(grep -E '^[A-Z_]+_VERSION=' "$T/.devcontainer/post-create.sh")
exit $status

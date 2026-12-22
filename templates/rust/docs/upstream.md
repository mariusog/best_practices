# The Rust setup and its upstream

The Rust setup in this repository is the Rust profile of
[mariusog/best_practices](https://github.com/mariusog/best_practices) (`templates/rust/`, laid down by
`./bootstrap.sh <dir> --lang rust`). Two kinds of file come from it.

| Kind | Files | After bootstrap |
|------|-------|-----------------|
| Held to the profile | `crates/xtask/` | Byte for byte the profile's. It names no repository: what differs is in `xtask.toml` and `config/rules.toml` |
| Started from the profile | `xtask.toml`, `config/rules.toml`, `Cargo.toml` (lints), `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.config/nextest.toml`, `.cargo/config.toml`, `.github/workflows/ci.yml`, the hooks, `docs/rust.md`, `docs/ratchets.md` | The repository's own. They grow with it |

## Taking a later fix to the profile

```sh
git clone --depth 1 https://github.com/mariusog/best_practices /tmp/best_practices
diff -r /tmp/best_practices/templates/rust/crates/xtask crates/xtask      # what changed upstream
rm -rf crates/xtask && cp -r /tmp/best_practices/templates/rust/crates/xtask crates/xtask
cargo test -p xtask && bin/ci
```

A new version can ask for a new key in `xtask.toml` or a new rule in `config/rules.toml`: the profile's own copies
of the two (`templates/rust/xtask.toml`, `templates/rust/config/rules.toml`) show it. The lists there are a
starting point, not a ceiling, so compare and take what applies; never replace this repository's files with them.
For the files that started from the profile, read the upstream diff and take a change by hand where it fits.

## Sending a fix upstream

A fix to `crates/xtask/` made here first goes to best_practices in the same week, as a pull request that copies
the crate back (`cp -r crates/xtask <best_practices>/templates/rust/crates/`). The crate must keep naming no
repository: a path, a suite or a rule that is this repository's goes in `xtask.toml` or `config/rules.toml`. The
diff above is empty again once both have it.

//! Keeps the per-crate clippy.toml files honest. clippy reads only the nearest
//! clippy.toml, so a crate with its own must repeat the root file's settings.
//! The crates that must replay from a seed are `[rust]` in `xtask.toml`.

use std::fs;
use std::path::Path;

use crate::config::tests::repository;

/// What a deterministic crate's clippy.toml must refuse.
const REFUSED: [&str; 7] = [
    "std::time::Instant::now",
    "std::time::SystemTime::now",
    "std::collections::hash_map::RandomState::new",
    "std::collections::HashMap",
    "std::collections::HashSet",
    "std::time::Instant",
    "std::time::SystemTime",
];

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn deterministic_crates_refuse_the_clock_and_unordered_collections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in repository().rust.deterministic_crates {
        let config = read(&root.join("crates").join(&name).join("clippy.toml"));
        let missing: Vec<&str> = REFUSED
            .into_iter()
            .filter(|p| !config.contains(&format!("path = \"{p}\"")))
            .collect();
        assert!(
            missing.is_empty(),
            "crates/{name}/clippy.toml does not refuse {missing:?}"
        );
        assert!(
            !config.contains("reason = \"\""),
            "crates/{name}/clippy.toml: every entry says what to use"
        );
    }
}

#[test]
fn a_crate_s_own_clippy_config_repeats_the_root_settings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shared = read(&root.join("clippy.toml"));
    let crates = fs::read_dir(root.join("crates")).expect("crates/ is readable");
    for own in crates
        .flatten()
        .map(|c| c.path().join("clippy.toml"))
        .filter(|p| p.exists())
    {
        assert!(
            read(&own).starts_with(&shared),
            "{} must start with the root clippy.toml",
            own.display()
        );
    }
}

#[test]
fn the_production_image_builds_with_the_pinned_toolchain() {
    let Some(stage) = repository().rust.image_stage else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let toolchain = read(&root.join("rust-toolchain.toml"));
    let channel = toolchain
        .lines()
        .find_map(|line| line.strip_prefix("channel = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap();

    let dockerfile = read(&root.join("Dockerfile"));

    let wanted = stage.replace("{channel}", channel);
    assert!(
        dockerfile.contains(&wanted),
        "the root Dockerfile has no {wanted:?}"
    );
}

#[test]
fn no_crate_takes_a_dependency_it_is_forbidden() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (package, crates) in repository().rust.forbidden_dependencies {
        for name in crates {
            let manifest = read(&root.join("crates").join(&name).join("Cargo.toml"));
            assert!(
                !manifest.contains(&package),
                "crates/{name} depends on {package}"
            );
        }
    }
}

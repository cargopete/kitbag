//! `cargo binstall kitbag` finds the release archive through `[package.metadata.binstall]`
//! in Cargo.toml. If that URL template stops matching the asset names that
//! `.github/workflows/release.yml` uploads, binstall silently falls back to compiling,
//! so this fails first.
use std::fs;
use std::path::Path;

fn repo_file(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

fn manifest() -> toml::Table {
    repo_file("Cargo.toml").parse().unwrap()
}

/// Targets in the release matrix: `{ target: X, os: Y }` lines.
fn release_targets() -> Vec<String> {
    repo_file(".github/workflows/release.yml")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- { target: "))
        .filter_map(|l| l.split(',').next())
        .map(str::to_string)
        .collect()
}

/// Expand a binstall template the way cargo-binstall does for the fields used here.
fn expand(t: &str, target: &str, version: &str, repo: &str) -> String {
    t.replace("{ repo }", repo)
        .replace("{ version }", version)
        .replace("{ target }", target)
}

#[test]
fn binstall_urls_match_release_asset_names() {
    let m = manifest();
    let pkg = &m["package"];
    let version = pkg["version"].as_str().unwrap();
    let repo = pkg["repository"].as_str().unwrap();
    let meta = &pkg["metadata"]["binstall"];
    let default_url = meta["pkg-url"].as_str().unwrap();
    let targets = release_targets();
    assert_eq!(targets.len(), 6, "release matrix changed: {targets:?}");
    for target in targets {
        let windows = target.contains("windows");
        let (url, fmt) = match meta["overrides"].get(&target) {
            Some(o) => (
                o["pkg-url"].as_str().unwrap_or(default_url),
                o.get("pkg-fmt")
                    .unwrap_or(&meta["pkg-fmt"])
                    .as_str()
                    .unwrap(),
            ),
            None => (default_url, meta["pkg-fmt"].as_str().unwrap()),
        };
        let expected_ext = if windows { "zip" } else { "tar.gz" };
        let expected_fmt = if windows { "zip" } else { "tgz" };
        assert_eq!(fmt, expected_fmt, "{target}: pkg-fmt");
        assert_eq!(
            expand(url, &target, version, repo),
            format!("{repo}/releases/download/v{version}/kitbag-{target}.{expected_ext}"),
            "{target}: binstall URL doesn't match the release asset"
        );
    }
}

#[test]
fn binstall_bin_dir_matches_archive_layout() {
    // The release archive holds the binary at its root (no folder), with the .exe
    // suffix on Windows: that is `{ bin }{ binary-ext }`.
    let m = manifest();
    assert_eq!(
        m["package"]["metadata"]["binstall"]["bin-dir"].as_str(),
        Some("{ bin }{ binary-ext }")
    );
    let rel = repo_file(".github/workflows/release.yml");
    assert!(
        rel.contains("archive: kitbag-$target"),
        "archive name changed"
    );
    assert!(rel.contains("tag") || rel.contains("v[0-9]"), "tag format");
}

#[test]
fn readme_lists_cargo_binstall() {
    assert!(repo_file("README.md").contains("cargo binstall kitbag"));
}

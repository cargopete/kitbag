//! The release workflow must smoke-test the Homebrew tap after a release (#194):
//! install from the tap on macOS, compare `kitbag --version` with the tag, and make
//! a failure visible. The job is not run here; this pins what it does.
use std::fs;
use std::path::Path;

fn release_yml() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/release.yml"))
        .unwrap()
}

fn job() -> String {
    let y = release_yml();
    let start = y.find("\n  homebrew-smoke:").expect("homebrew-smoke job");
    y[start..].to_string()
}

#[test]
fn homebrew_job_installs_from_the_tap_on_macos_and_checks_the_version() {
    let j = job();
    assert!(j.contains("runs-on: macos-latest"));
    assert!(j.contains("needs: binaries"));
    assert!(j.contains("brew install cargopete/tap/kitbag"));
    assert!(j.contains("kitbag --version"));
    assert!(j.contains("TAG: ${{ github.ref_name }}"));
    assert!(j.contains("kitbag $want"), "must compare against the tag");
}

#[test]
fn homebrew_job_failure_is_visible() {
    let j = job();
    assert!(j.contains("exit 1"), "a mismatch must fail the job");
    assert!(j.contains("if: failure()") && j.contains("gh issue create"));
    assert!(j.contains("issues: write"));
}

#[test]
fn version_flag_prints_name_and_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_kitbag"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("kitbag {}", env!("CARGO_PKG_VERSION")),
        "the release job compares this exact string"
    );
}

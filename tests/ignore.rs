//! Ignore files: opt-in capture and apply, round trip, warnings, undo.

mod common;

use std::fs;

use common::*;
use kitbag::profile_io;
use predicates::str::contains;

/// A project with Cursor and Gemini CLI ignore files and a Claude Code one
/// (which has no ignore file).
fn project(sb: &Sandbox) {
    let p = sb.project();
    fs::create_dir_all(p.join(".cursor")).unwrap();
    fs::write(p.join(".cursor/mcp.json"), "{}\n").unwrap();
    fs::write(p.join(".cursorignore"), "# mine\n.env\ndist/\n").unwrap();
    fs::create_dir_all(p.join(".gemini")).unwrap();
    fs::write(p.join(".gemini/settings.json"), "{}\n").unwrap();
    fs::write(p.join(".geminiignore"), "dist/\nnode_modules/\n").unwrap();
    fs::write(p.join("CLAUDE.md"), "hi\n").unwrap();
}

fn capture(sb: &Sandbox, include: bool) {
    let mut c = sb.cli();
    c.args([
        "capture",
        "--from",
        "cursor,gemini-cli,claude-code",
        "--project",
    ])
    .arg(sb.project())
    .args(["-o", "prof"]);
    if include {
        c.args(["--include", "ignore"]);
    }
    c.assert().success();
}

fn apply(sb: &Sandbox, to: &str) -> assert_cmd::assert::Assert {
    sb.cli()
        .args(["apply", "prof", "--to", to, "--project"])
        .arg(sb.project())
        .arg("--yes")
        .assert()
        .success()
}

#[test]
fn capture_is_off_by_default_and_reads_both_files_with_the_flag() {
    let sb = Sandbox::empty();
    project(&sb);
    capture(&sb, false);
    assert!(profile_io::load(&sb.path("prof")).unwrap().ignore.is_none());

    capture_force(&sb);
    let ig = profile_io::load(&sb.path("prof")).unwrap().ignore.unwrap();
    assert!(ig.enabled);
    assert_eq!(ig.patterns, [".env", "dist/", "node_modules/"]);
}

fn capture_force(sb: &Sandbox) {
    sb.cli()
        .args([
            "capture",
            "--from",
            "cursor,gemini-cli,claude-code",
            "--project",
        ])
        .arg(sb.project())
        .args(["-o", "prof", "--force", "--include", "ignore"])
        .assert()
        .success();
}

#[test]
fn a_disabled_list_is_never_written() {
    let sb = Sandbox::empty();
    fs::create_dir_all(sb.project().join(".cursor")).unwrap();
    fs::create_dir_all(sb.path("prof")).unwrap();
    fs::write(
        sb.path("prof/kitbag.toml"),
        "kitbag = 1\nname = \"p\"\n[ignore]\nenabled = false\npatterns = [\".env\"]\n",
    )
    .unwrap();
    apply(&sb, "cursor");
    assert!(!sb.project().join(".cursorignore").exists());
}

#[test]
fn apply_writes_a_block_keeps_user_lines_warns_and_undoes() {
    let sb = Sandbox::empty();
    fs::create_dir_all(sb.project().join(".cursor")).unwrap();
    fs::create_dir_all(sb.path("prof")).unwrap();
    fs::write(
        sb.path("prof/kitbag.toml"),
        "kitbag = 1\nname = \"p\"\n[ignore]\nenabled = true\npatterns = [\".env\", \"dist/\"]\n",
    )
    .unwrap();
    fs::write(sb.project().join(".cursorignore"), "mine/\n").unwrap();
    fs::write(sb.project().join("CLAUDE.md"), "hi\n").unwrap();
    apply(&sb, "cursor,gemini-cli,claude-code").stdout(contains("no ignore file"));

    let cursor = fs::read_to_string(sb.project().join(".cursorignore")).unwrap();
    assert!(cursor.starts_with("mine/\n"), "{cursor}");
    assert!(cursor.contains(".env\ndist/\n"), "{cursor}");
    let gemini = fs::read_to_string(sb.project().join(".geminiignore")).unwrap();
    assert!(gemini.contains(".env\ndist/\n"), "{gemini}");

    // A second apply changes nothing.
    apply(&sb, "cursor,gemini-cli");
    assert_eq!(
        fs::read_to_string(sb.project().join(".cursorignore")).unwrap(),
        cursor
    );

    sb.cli().arg("undo").assert().success();
    assert_eq!(
        fs::read_to_string(sb.project().join(".cursorignore")).unwrap(),
        "mine/\n"
    );
    assert!(!sb.project().join(".geminiignore").exists());
}

#[test]
fn round_trip_apply_then_capture_gives_the_same_list() {
    let sb = Sandbox::empty();
    project(&sb);
    capture_force(&sb);
    let want = profile_io::load(&sb.path("prof")).unwrap().ignore;
    apply(&sb, "cursor,gemini-cli");
    capture_force(&sb);
    assert_eq!(profile_io::load(&sb.path("prof")).unwrap().ignore, want);
}

#[test]
fn recapture_without_the_flag_keeps_the_list() {
    let sb = Sandbox::empty();
    project(&sb);
    capture_force(&sb);
    sb.cli()
        .args(["capture", "--from", "cursor", "--project"])
        .arg(sb.project())
        .args(["-o", "prof", "--force"])
        .assert()
        .success();
    assert!(profile_io::load(&sb.path("prof")).unwrap().ignore.is_some());
}

#[test]
fn bad_patterns_are_refused() {
    let sb = Sandbox::empty();
    fs::create_dir_all(sb.path("prof")).unwrap();
    fs::write(
        sb.path("prof/kitbag.toml"),
        "kitbag = 1\nname = \"p\"\n[ignore]\nenabled = true\npatterns = [\"# x\"]\n",
    )
    .unwrap();
    assert!(profile_io::load(&sb.path("prof")).is_err());
}

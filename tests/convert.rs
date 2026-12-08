//! `kitbag convert --from X --to Y`: capture in memory and apply in one step (#188).
mod common;

use std::fs;

use common::*;
use predicates::prelude::*;
use predicates::str::contains;

fn claude_setup(sb: &Sandbox) {
    let home = sb.home();
    fs::create_dir_all(home.join(".claude/rules")).unwrap();
    fs::write(home.join(".claude/CLAUDE.md"), "Prefer small diffs.\n").unwrap();
    fs::write(home.join(".claude/rules/style.md"), "Use tabs.\n").unwrap();
    fs::write(
        home.join(".claude.json"),
        r#"{"mcpServers":{"docs":{"command":"npx","args":["-y","docs-mcp"],
            "env":{"DOCS_API_KEY":"sk-live-0123456789abcdefghij"}}}}"#,
    )
    .unwrap();
}

/// Every file under the sandbox that isn't the source setup or kitbag's own state.
fn written_anywhere(sb: &Sandbox, needle: &str) -> bool {
    all_text_under(&sb.home()).contains(needle)
}

#[test]
fn converts_claude_code_to_two_targets_without_writing_a_profile() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    sb.cli()
        .args([
            "convert",
            "--from",
            "claude-code",
            "--to",
            "codex,cursor",
            "--yes",
        ])
        .assert()
        .success()
        .stdout(contains("Converting").and(contains("kitbag undo")));
    assert!(
        sb.read("home/.codex/AGENTS.md")
            .contains("Prefer small diffs.")
    );
    assert!(sb.home().join(".cursor/mcp.json").exists());
    assert!(sb.read("home/.cursor/mcp.json").contains("docs-mcp"));
    // No profile directory is left behind, in the working directory or the home.
    assert!(!sb.path("kitbag.toml").exists());
    assert!(!sb.home().join("kitbag.toml").exists());
}

#[test]
fn secrets_are_redacted_like_capture_does() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    sb.cli()
        .args(["convert", "--from", "claude-code", "--to", "codex", "--yes"])
        .assert()
        .success()
        .stdout(contains("Secrets replaced with env references").and(contains("DOCS_API_KEY")));
    assert!(!written_anywhere(&sb, "sk-live-0123456789abcdefghij"));
    assert!(sb.read("home/.codex/config.toml").contains("DOCS_API_KEY"));
}

#[test]
fn without_yes_it_shows_the_plan_and_refuses_when_not_interactive() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    sb.cli()
        .args(["convert", "--from", "claude-code", "--to", "codex"])
        .assert()
        .code(2)
        .stderr(contains("--yes"));
    assert!(!sb.home().join(".codex").exists());
    sb.cli()
        .args([
            "convert",
            "--from",
            "claude-code",
            "--to",
            "codex",
            "--dry-run",
        ])
        .assert()
        .success()
        .stdout(contains("nothing written"));
    assert!(!sb.home().join(".codex").exists());
}

#[test]
fn history_records_the_convert_and_undo_reverts_it() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    sb.cli()
        .args(["convert", "--from", "claude-code", "--to", "codex", "--yes"])
        .assert()
        .success();
    sb.cli()
        .arg("history")
        .assert()
        .success()
        .stdout(contains("applied"));
    sb.cli()
        .arg("undo")
        .assert()
        .success()
        .stdout(contains("Undid"));
    assert!(!sb.home().join(".codex").exists());
    assert!(
        sb.home().join(".claude/CLAUDE.md").exists(),
        "source untouched"
    );
}

#[test]
fn save_profile_keeps_the_profile() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    let keep = sb.path("kept");
    sb.cli()
        .args([
            "convert",
            "--from",
            "claude-code",
            "--to",
            "codex",
            "--yes",
            "--save-profile",
        ])
        .arg(&keep)
        .assert()
        .success();
    assert!(keep.join("kitbag.toml").exists());
    assert!(
        !fs::read_to_string(keep.join("kitbag.toml"))
            .unwrap()
            .contains("sk-live-0123456789abcdefghij")
    );
}

#[test]
fn project_scope_converts_claude_code_to_codex() {
    let sb = Sandbox::empty();
    let proj = sb.project();
    fs::create_dir_all(&proj).unwrap();
    fs::write(proj.join("CLAUDE.md"), "Project rule.\n").unwrap();
    sb.cli()
        .args([
            "convert",
            "--from",
            "claude-code",
            "--to",
            "codex",
            "--yes",
            "--project",
        ])
        .arg(&proj)
        .assert()
        .success();
    assert!(
        fs::read_to_string(proj.join("AGENTS.md"))
            .unwrap()
            .contains("Project rule.")
    );
}

#[test]
fn same_tool_on_both_sides_is_refused() {
    let sb = Sandbox::empty();
    claude_setup(&sb);
    sb.cli()
        .args([
            "convert",
            "--from",
            "claude-code",
            "--to",
            "claude-code,codex",
            "--yes",
        ])
        .assert()
        .code(2)
        .stderr(contains("both --from and --to"));
}

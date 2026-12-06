//! `kitbag status --check-source`: has the git source moved since the last
//! apply? Answered with `git ls-remote`, without cloning or writing.

mod common;

use common::*;
use predicates::prelude::*;
use predicates::str::contains;

/// A `file://` repository applied once at its first commit. Returns the
/// sandbox, the source (`<url>@main`), the repository path and the applied SHA.
fn applied() -> (Sandbox, String, std::path::PathBuf, String) {
    let sb = Sandbox::empty();
    let url = sb.git_profile(
        "repo",
        &[
            ("kitbag.toml", "kitbag = 1\nname = \"moving\"\n"),
            ("instructions.md", "First.\n"),
        ],
    );
    let repo = sb.path("repo");
    git(&repo, &["branch", "-q", "-M", "main"]);
    let first = git_out(&repo, &["rev-parse", "HEAD"]);
    let src = format!("{url}@main");
    sb.cli()
        .args(["apply", &src, "--to", "claude-code", "--yes"])
        .assert()
        .success();
    (sb, src, repo, first)
}

fn advance(repo: &std::path::Path) -> String {
    std::fs::write(repo.join("instructions.md"), "Second.\n").unwrap();
    git(repo, &["commit", "-q", "-am", "second"]);
    git_out(repo, &["rev-parse", "HEAD"])
}

#[test]
fn an_unchanged_source_exits_0_and_prints_equal_shas() {
    if !has_git() {
        return;
    }
    let (sb, src, _, first) = applied();
    sb.cli()
        .args(["status", &src, "--check-source", "--exit-code"])
        .assert()
        .success()
        .stdout(
            contains(format!("applied  {first}"))
                .and(contains(format!("head     {first}")))
                .and(contains("unchanged")),
        );
}

#[test]
fn a_source_advanced_by_one_commit_exits_1_and_prints_both_shas() {
    if !has_git() {
        return;
    }
    let (sb, src, repo, first) = applied();
    let second = advance(&repo);
    let before = sb.read("home/.claude/CLAUDE.md");
    sb.cli()
        .args(["status", &src, "--check-source", "--exit-code"])
        .assert()
        .code(1)
        .stdout(
            contains(format!("applied  {first}"))
                .and(contains(format!("head     {second}")))
                .and(contains("moved")),
        );
    // Reports without --exit-code, and changes nothing on disk.
    sb.cli()
        .args(["status", &src, "--check-source"])
        .assert()
        .success();
    assert_eq!(sb.read("home/.claude/CLAUDE.md"), before);
}

#[test]
fn json_carries_the_source_ref_and_both_shas() {
    if !has_git() {
        return;
    }
    let (sb, src, repo, first) = applied();
    let second = advance(&repo);
    let out = sb
        .cli()
        .args(["status", &src, "--check-source", "--json", "--exit-code"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["source"].as_str().unwrap().starts_with("file:///"));
    assert_eq!(v["ref"], "main");
    assert_eq!(v["recorded"], first.as_str());
    assert_eq!(v["head"], second.as_str());
    assert_eq!(v["moved"], true);
}

#[test]
fn an_annotated_tag_is_compared_by_its_commit() {
    if !has_git() {
        return;
    }
    let (sb, _, repo, first) = applied();
    git(&repo, &["tag", "-a", "-m", "v1", "v1"]);
    let url = file_url(&repo);
    sb.cli()
        .args([
            "apply",
            &format!("{url}@v1"),
            "--to",
            "claude-code",
            "--yes",
        ])
        .assert()
        .success();
    sb.cli()
        .args([
            "status",
            &format!("{url}@v1"),
            "--check-source",
            "--exit-code",
        ])
        .assert()
        .success()
        .stdout(contains(format!("head     {first}")));
}

#[test]
fn a_commit_pin_does_not_move_and_a_local_directory_has_no_commit() {
    if !has_git() {
        return;
    }
    let (sb, src, repo, first) = applied();
    let url = src.trim_end_matches("@main");
    advance(&repo);
    sb.cli()
        .args([
            "status",
            &format!("{url}@{first}"),
            "--check-source",
            "--exit-code",
        ])
        .assert()
        .success()
        .stdout(contains("pinned"));
    sb.cli()
        .args(["status", repo.to_str().unwrap(), "--check-source"])
        .assert()
        .failure()
        .stderr(contains("no commit to compare"));
}

#[test]
fn an_unreachable_source_is_an_error_not_a_move() {
    if !has_git() {
        return;
    }
    let (sb, src, _, _) = applied();
    let gone = sb.path("nowhere-at-all");
    let url = file_url(&gone);
    assert!(!src.starts_with(&url));
    let out = sb
        .cli()
        .args([
            "status",
            &format!("{url}@main"),
            "--check-source",
            "--exit-code",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "an error, not the 1 of a move");
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("could not reach"), "{all}");
    assert!(!all.contains("moved"), "{all}");
}

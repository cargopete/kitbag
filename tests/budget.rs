//! `kitbag doctor SOURCE --budget`: always-loaded text per tool (#172).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::Sandbox;
use serde_json::Value;

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// A profile with known text. Always-loaded sizes, in bytes and chars:
/// instructions "héllo wörld" is 13 bytes and 11 chars (3 tokens); rule
/// `style` + "Keep it short" is 18 and 18 (5); skill `lint` + "Run the linter"
/// is 18 and 18 (5); skill `bare` has no description (4 and 4, 1).
fn fixture(sb: &Sandbox) -> PathBuf {
    let dir = sb.path("profile");
    write(&dir.join("kitbag.toml"), "kitbag = 1\nname = \"fx\"\n");
    write(&dir.join("instructions.md"), "héllo wörld");
    write(
        &dir.join("rules/style.md"),
        "---\ndescription: Keep it short\n---\nA long body that is never counted.\n",
    );
    write(
        &dir.join("skills/lint/SKILL.md"),
        "---\ndescription: Run the linter\n---\nA long body that is never counted.\n",
    );
    write(&dir.join("skills/bare/SKILL.md"), "Just a body.\n");
    dir
}

fn budget(sb: &Sandbox, dir: &Path, extra: &[&str]) -> (i32, Value, String) {
    let out = sb
        .cli()
        .args(["doctor"])
        .arg(dir)
        .args(["--budget", "--to", "claude-code", "--json"])
        .args(extra)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let json = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap(), json, text)
}

#[test]
fn a_skill_with_no_description_is_flagged_and_the_exit_is_zero() {
    let sb = Sandbox::empty();
    let dir = fixture(&sb);
    let (code, v, _) = budget(&sb, &dir, &[]);
    assert_eq!(code, 0);
    let findings = v["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["kind"], "skill");
    assert_eq!(findings[0]["name"], "bare");
    assert_eq!(findings[0]["code"], "missing-description");

    let human = sb
        .cli()
        .arg("doctor")
        .arg(&dir)
        .args(["--budget", "--to", "claude-code"])
        .assert()
        .success();
    let out = String::from_utf8(human.get_output().stdout.clone()).unwrap();
    assert!(out.contains("skill 'bare' has no description"), "{out}");
}

#[test]
fn a_rule_with_no_description_is_flagged() {
    let sb = Sandbox::empty();
    let dir = fixture(&sb);
    write(&dir.join("rules/plain.md"), "Just a body.\n");
    let (code, v, _) = budget(&sb, &dir, &[]);
    assert_eq!(code, 0);
    let kinds: Vec<_> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{}:{}",
                f["kind"].as_str().unwrap(),
                f["name"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(kinds, ["rule:plain", "skill:bare"]);
}

#[test]
fn known_text_gives_the_expected_bytes_and_tokens() {
    let sb = Sandbox::empty();
    let dir = fixture(&sb);
    let (_, v, _) = budget(&sb, &dir, &[]);
    let tool = &v["tools"][0];
    assert_eq!(tool["id"], "claude-code");
    let item = |kind: &str, name: &str| {
        tool["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["kind"] == kind && i["name"] == name)
            .map(|i| (i["bytes"].as_u64().unwrap(), i["tokens"].as_u64().unwrap()))
            .unwrap_or_else(|| panic!("no {kind} {name} in {tool}"))
    };
    assert_eq!(item("instructions", "instructions"), (13, 3));
    assert_eq!(item("rule", "style"), (18, 5));
    assert_eq!(item("skill", "lint"), (18, 5));
    assert_eq!(item("skill", "bare"), (4, 1));
    assert_eq!(tool["bytes"], 53);
    assert_eq!(tool["tokens"], 14);

    let human = sb
        .cli()
        .arg("doctor")
        .arg(&dir)
        .args(["--budget", "--to", "claude-code"])
        .assert()
        .success();
    let out = String::from_utf8(human.get_output().stdout.clone()).unwrap();
    assert!(out.contains("53 bytes, ~14 tokens"), "{out}");
}

#[test]
fn max_tokens_sets_the_exit_code() {
    let sb = Sandbox::empty();
    let dir = fixture(&sb);
    let (code, v, _) = budget(&sb, &dir, &["--max-tokens", "1"]);
    assert_eq!(code, 1);
    assert_eq!(v["tools"][0]["over_budget"], true);
    let (code, v, _) = budget(&sb, &dir, &["--max-tokens", "14"]);
    assert_eq!(code, 0, "a total equal to the limit is not over it");
    assert_eq!(v["tools"][0]["over_budget"], false);
    let (code, _, _) = budget(&sb, &dir, &["--max-tokens", "100000"]);
    assert_eq!(code, 0);
}

#[test]
fn budget_cannot_be_combined_with_why_or_mcp_tokens() {
    let sb = Sandbox::empty();
    let dir = fixture(&sb);
    for other in ["--why", "--mcp-tokens"] {
        sb.cli()
            .arg("doctor")
            .arg(&dir)
            .args(["--budget", other])
            .assert()
            .failure()
            .code(2);
    }
}

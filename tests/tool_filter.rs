//! `tools_allow` / `tools_deny`: each target's translation, what the plan says
//! about the rest, and the way back through capture.

mod common;

use common::*;
use kitbag::adapters::{Level, Scope};
use kitbag::engine::Plan;
use kitbag::model::{McpServer, Profile};
use kitbag::profile_io;
use serde_json::json;

fn profile(allow: &[&str], deny: &[&str]) -> Profile {
    let own = |l: &[&str]| l.iter().map(|t| t.to_string()).collect();
    let mut p = Profile::new("filters");
    p.mcp_servers.insert(
        "github".into(),
        McpServer {
            command: Some("npx".into()),
            args: vec!["-y".into(), "server-github".into()],
            tools_allow: own(allow),
            tools_deny: own(deny),
            ..Default::default()
        },
    );
    p
}

fn both() -> Profile {
    profile(&["get_issue", "list_issues"], &["delete_repo"])
}

fn lines(p: &Plan, target: &str) -> Vec<String> {
    p.notes
        .iter()
        .filter(|n| n.target == target && n.message.contains("tool filter"))
        .inspect(|n| assert_eq!(n.level, Level::Warn))
        .map(|n| n.message.clone())
        .collect()
}

/// Apply [`both`] to a clean home and capture it again.
fn round_trip(target: &str) -> (Sandbox, Plan, McpServer) {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let plan_ = apply(&sb, &both(), &[target], &env);
    assert!(
        plan(&both(), &[target], &env).changes.is_empty(),
        "{target}: second apply"
    );
    let back = capture(&[target], &env).profile.mcp_servers["github"].clone();
    (sb, plan_, back)
}

fn assert_both(target: &str, back: &McpServer) {
    assert_eq!(back.tools_allow, ["get_issue", "list_issues"], "{target}");
    assert_eq!(back.tools_deny, ["delete_repo"], "{target}");
}

#[test]
fn codex() {
    let (sb, p, back) = round_trip("codex");
    let text = sb.read("home/.codex/config.toml");
    assert!(
        text.contains(r#"enabled_tools = ["get_issue", "list_issues"]"#),
        "{text}"
    );
    assert!(
        text.contains(r#"disabled_tools = ["delete_repo"]"#),
        "{text}"
    );
    assert!(lines(&p, "codex").is_empty());
    assert_both("codex", &back);
}

#[test]
fn gemini() {
    let (sb, p, back) = round_trip("gemini-cli");
    let s = &sb.json("home/.gemini/settings.json")["mcpServers"]["github"];
    assert_eq!(s["includeTools"], json!(["get_issue", "list_issues"]));
    assert_eq!(s["excludeTools"], json!(["delete_repo"]));
    assert!(lines(&p, "gemini-cli").is_empty());
    assert_both("gemini-cli", &back);
}

#[test]
fn antigravity() {
    let (sb, p, back) = round_trip("antigravity");
    let s = &sb.json("home/.gemini/config/mcp_config.json")["mcpServers"]["github"];
    assert_eq!(s["enabledTools"], json!(["get_issue", "list_issues"]));
    assert_eq!(s["disabledTools"], json!(["delete_repo"]));
    assert!(lines(&p, "antigravity").is_empty());
    assert_both("antigravity", &back);
}

#[test]
fn hermes() {
    let (sb, p, back) = round_trip("hermes");
    let text = sb.read("home/.hermes/config.yaml");
    assert!(
        text.contains("include") && text.contains("exclude"),
        "{text}"
    );
    assert!(lines(&p, "hermes").is_empty());
    assert_both("hermes", &back);
}

#[test]
fn copilot_takes_denials_out_of_its_allow_list() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let prof = profile(&["get_issue", "delete_repo"], &["delete_*"]);
    let p = apply(&sb, &prof, &["copilot"], &env);
    let s = &sb.json("home/.copilot/mcp-config.json")["mcpServers"]["github"];
    assert_eq!(s["tools"], json!(["get_issue"]));
    assert!(lines(&p, "copilot").is_empty());
    let back = capture(&["copilot"], &env).profile.mcp_servers["github"].clone();
    assert_eq!(back.tools_allow, ["get_issue"]);

    let sb = Sandbox::empty();
    let p = plan(
        &profile(&[], &["delete_repo"]),
        &["copilot"],
        &sb.env(Scope::User),
    );
    assert!(lines(&p, "copilot")[0].contains("unsupported"));
}

#[test]
fn roo_has_a_deny_list_only() {
    let (sb, p, back) = round_trip("roo");
    let env = sb.env(Scope::User);
    let file = kitbag::adapters::get("roo")
        .unwrap()
        .locations(&env)
        .into_iter()
        .map(|(_, p)| p)
        .find(|p| p.ends_with("mcp_settings.json"))
        .unwrap();
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains("\"disabledTools\""), "{text}");
    assert!(!text.contains("get_issue"), "{text}");
    assert!(lines(&p, "roo")[0].contains("unsupported"));
    assert_eq!(back.tools_deny, ["delete_repo"]);
}

#[test]
fn claude_code_denies_in_settings_and_keeps_the_users_rules() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    std::fs::create_dir_all(sb.path("home/.claude")).unwrap();
    std::fs::write(
        sb.path("home/.claude/settings.json"),
        r#"{"theme": "dark", "permissions": {"allow": ["Read"], "deny": ["WebFetch"]}}"#,
    )
    .unwrap();
    let prof = profile(&["get_issue"], &["delete_*", "get_?"]);
    let p = apply(&sb, &prof, &["claude-code"], &env);
    let s = sb.json("home/.claude/settings.json");
    assert_eq!(
        s["permissions"],
        json!({"allow": ["Read"], "deny": ["WebFetch", "mcp__github__delete_*"]})
    );
    assert_eq!(s["theme"], "dark");
    let said = lines(&p, "claude-code");
    assert!(
        said.iter().any(|l| l.contains("no documented allow list")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|l| l.contains("'get_?'") && l.contains("NOT denied")),
        "{said:?}"
    );
    let back = capture(&["claude-code"], &env).profile.mcp_servers["github"].clone();
    assert_eq!(back.tools_deny, ["delete_*"]);
}

#[test]
fn every_other_mcp_target_says_unsupported() {
    for target in [
        "cursor",
        "claude-desktop",
        "opencode",
        "grok-build",
        "windsurf",
        "zed",
        "amp",
        "cline",
        "continue",
    ] {
        let sb = Sandbox::empty();
        let p = plan(&both(), &[target], &sb.env(Scope::User));
        let said = lines(&p, target);
        assert!(
            said.iter()
                .any(|l| l.contains("unsupported") && l.contains("NO tool restriction")),
            "{target}: {said:?}"
        );
    }
}

#[test]
fn the_users_own_filters_stay() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    std::fs::create_dir_all(sb.path("home/.gemini")).unwrap();
    std::fs::write(
        sb.path("home/.gemini/settings.json"),
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "server-github"], "excludeTools": ["mine"], "timeout": 5}}}"#,
    )
    .unwrap();
    apply(&sb, &both(), &["gemini-cli"], &env);
    let s = &sb.json("home/.gemini/settings.json")["mcpServers"]["github"];
    assert_eq!(s["excludeTools"], json!(["mine", "delete_repo"]));
    assert_eq!(s["timeout"], 5);
}

#[test]
fn recapture_keeps_what_a_tool_cannot_hold() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let prof = profile(&["get_issue", "list_*"], &["delete_*", "rm"]);
    apply(&sb, &prof, &["codex"], &env);
    let mut new = capture(&["codex"], &env).profile;
    kitbag::tool_filter::keep(&mut new, &prof);
    assert_eq!(
        new.mcp_servers["github"].tools_allow,
        ["get_issue", "list_*"]
    );
    assert_eq!(new.mcp_servers["github"].tools_deny, ["delete_*", "rm"]);
    let dir = sb.path("profile");
    profile_io::save(&new, &dir, false).unwrap();
    assert_eq!(profile_io::load(&dir).unwrap().mcp_servers, new.mcp_servers);
}

#[test]
fn tools_that_differ_only_in_filters_are_one_server() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    apply(&sb, &both(), &["claude-code", "codex"], &env);
    let r = capture(&["claude-code", "codex"], &env);
    assert!(
        !r.notes.iter().any(|n| n.message.contains("differs")),
        "{:?}",
        r.notes
    );
    assert_both("merged", &r.profile.mcp_servers["github"]);
}

#[test]
fn list_targets_shows_support() {
    let sb = Sandbox::empty();
    let out = sb.cli().args(["list-targets", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let of = |id: &str| {
        v.as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()["mcp_tool_filters"]
            .clone()
    };
    assert_eq!(of("codex"), "allow,deny");
    assert_eq!(of("cursor"), "-");
}

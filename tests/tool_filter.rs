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
    let r = capture(&["codex"], &env);
    let mut new = r.profile;
    kitbag::tool_filter::keep(&mut new, &prof, &r.filters);
    assert_eq!(
        new.mcp_servers["github"].tools_allow,
        ["get_issue", "list_*"]
    );
    assert_eq!(new.mcp_servers["github"].tools_deny, ["delete_*", "rm"]);
    let dir = sb.path("profile");
    profile_io::save(&new, &dir, false).unwrap();
    assert_eq!(profile_io::load(&dir).unwrap().mcp_servers, new.mcp_servers);
}

/// Apply `prof` to codex, drop `delete_repo` from its allow list by hand, then
/// `capture --force` over the profile.
fn recapture_after_removal(allow: &[&str]) -> Vec<String> {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let prof = profile(allow, &[]);
    let dir = sb.path("profile");
    profile_io::save(&prof, &dir, false).unwrap();
    apply(&sb, &prof, &["codex"], &env);
    let file = sb.path("home/.codex/config.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(r#", "delete_repo""#), "{text}");
    std::fs::write(&file, text.replace(r#", "delete_repo""#, "")).unwrap();
    sb.cli()
        .args(["capture", "--from", "codex", "--force", "-o"])
        .arg(&dir)
        .assert()
        .success();
    profile_io::load(&dir).unwrap().mcp_servers["github"]
        .tools_allow
        .clone()
}

#[test]
fn recapture_keeps_an_exact_removal() {
    assert_eq!(
        recapture_after_removal(&["get_issue", "delete_repo"]),
        ["get_issue"]
    );
    // A glob the tool never held does not bring the removed name back.
    assert_eq!(
        recapture_after_removal(&["get_issue", "delete_repo", "list_*"]),
        ["get_issue"]
    );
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

/// Recapture `prof` after applying it to `tools`.
fn recaptured(prof: &Profile, tools: &[&str]) -> McpServer {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    apply(&sb, prof, tools, &env);
    let r = capture(tools, &env);
    let mut new = r.profile;
    kitbag::tool_filter::keep(&mut new, prof, &r.filters);
    new.mcp_servers["github"].clone()
}

#[test]
fn recapture_restores_only_what_the_tools_cannot_hold() {
    let globbed = profile(&["get_issue", "list_*"], &[]);
    for tools in [
        &["codex"][..],
        &["copilot"],
        &["roo"],
        &["codex", "hermes"],
        &["hermes", "codex"],
    ] {
        assert_eq!(
            recaptured(&globbed, tools).tools_allow,
            ["get_issue", "list_*"],
            "{tools:?}"
        );
    }
    // Only globs: nothing is written, so nothing is captured.
    assert_eq!(
        recaptured(&profile(&["list_*"], &[]), &["codex"]).tools_allow,
        ["list_*"]
    );
    // Taken out because it is denied, which is not a removal.
    let pruned = profile(&["get_issue", "delete_repo"], &["delete_repo"]);
    assert_eq!(
        recaptured(&pruned, &["copilot"]).tools_allow,
        ["get_issue", "delete_repo"]
    );
}

#[test]
fn a_removal_in_one_of_two_tools_is_not_explained_by_the_other() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let prof = profile(&["get_issue", "list_*"], &[]);
    apply(&sb, &prof, &["codex", "hermes"], &env);
    let file = sb.path("home/.hermes/config.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(r#", "list_*""#), "{text}");
    std::fs::write(&file, text.replace(r#", "list_*""#, "")).unwrap();
    let r = capture(&["codex", "hermes"], &env);
    let mut new = r.profile;
    kitbag::tool_filter::keep(&mut new, &prof, &r.filters);
    assert_eq!(new.mcp_servers["github"].tools_allow, ["get_issue"]);
}

/// Write `file` (under the sandbox) holding a `github` entry.
fn seed(sb: &Sandbox, file: &str, text: &str) {
    let path = sb.path(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const COPILOT_FILE: &str = "home/.copilot/mcp-config.json";

fn copilot_entry(tools: &str) -> String {
    format!(
        r#"{{"mcpServers": {{"github": {{"type": "stdio", "command": "npx", "args": ["-y", "server-github"], "tools": {tools}}}}}}}"#
    )
}

#[test]
fn adding_to_an_empty_allow_list_is_said() {
    for (target, file, text) in [
        ("copilot", COPILOT_FILE, copilot_entry("[]")),
        (
            "hermes",
            "home/.hermes/config.yaml",
            "mcp_servers:\n  github:\n    command: \"npx\"\n    args: [\"-y\", \"server-github\"]\n    tools:\n      include: []\n".to_string(),
        ),
        ("codex", CODEX_FILE, codex_entry("[]")),
        ("gemini-cli", GEMINI_FILE, json_entry("includeTools", "[]")),
        ("antigravity", ANTIGRAVITY_FILE, json_entry("enabledTools", "[]")),
    ] {
        let sb = Sandbox::empty();
        seed(&sb, file, &text);
        let p = plan(&profile(&["a"], &[]), &[target], &sb.env(Scope::User));
        let said = lines(&p, target);
        assert!(
            said.iter().any(|l| l.ends_with(
                "replaces the allow list the entry had (none) with the profile's ('a')"
            )),
            "{target}: {said:?}"
        );
    }
}

#[test]
fn copilot_no_tools_survives_capture_into_a_fresh_home() {
    let from = Sandbox::empty();
    seed(&from, COPILOT_FILE, &copilot_entry("[]"));
    let prof = capture(&["copilot"], &from.env(Scope::User)).profile;
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let p = apply(&sb, &prof, &["copilot"], &env);
    assert_eq!(
        sb.json(COPILOT_FILE)["mcpServers"]["github"]["tools"],
        json!([])
    );
    assert!(lines(&p, "copilot").is_empty());
    assert!(plan(&prof, &["copilot"], &env).changes.is_empty());
}

const CODEX_FILE: &str = "home/.codex/config.toml";
const GEMINI_FILE: &str = "home/.gemini/settings.json";
const ANTIGRAVITY_FILE: &str = "home/.gemini/config/mcp_config.json";

fn json_entry(key: &str, tools: &str) -> String {
    format!(
        r#"{{"mcpServers": {{"github": {{"command": "npx", "args": ["-y", "server-github"], "{key}": {tools}}}}}}}"#
    )
}

fn codex_entry(tools: &str) -> String {
    format!(
        "[mcp_servers.github]\ncommand = \"npx\"\nargs = [\"-y\", \"server-github\"]\nenabled_tools = {tools}\n"
    )
}

/// Capture an entry with an empty allow list and apply it to an empty home.
fn no_tools_into_a_fresh_home(target: &str, file: &str, text: &str) -> (Sandbox, Plan) {
    let from = Sandbox::empty();
    seed(&from, file, text);
    let prof = capture(&[target], &from.env(Scope::User)).profile;
    assert_eq!(prof.mcp_servers["github"].tools_deny, ["*"], "{target}");
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let p = apply(&sb, &prof, &[target], &env);
    assert!(plan(&prof, &[target], &env).changes.is_empty(), "{target}");
    (sb, p)
}

#[test]
fn codex_no_tools_survives_capture_into_a_fresh_home() {
    let (sb, p) = no_tools_into_a_fresh_home("codex", CODEX_FILE, &codex_entry("[]"));
    let text = sb.read(CODEX_FILE);
    assert!(text.contains("enabled_tools = []"), "{text}");
    assert!(lines(&p, "codex").is_empty());
}

#[test]
fn gemini_no_tools_survives_capture_into_a_fresh_home() {
    let text = json_entry("includeTools", "[]");
    let (sb, p) = no_tools_into_a_fresh_home("gemini-cli", GEMINI_FILE, &text);
    let s = &sb.json(GEMINI_FILE)["mcpServers"]["github"];
    assert_eq!(s["includeTools"], json!([]));
    assert!(lines(&p, "gemini-cli").is_empty());
}

#[test]
fn antigravity_empty_allow_list_survives_capture_and_is_flagged() {
    let text = json_entry("enabledTools", "[]");
    let (sb, p) = no_tools_into_a_fresh_home("antigravity", ANTIGRAVITY_FILE, &text);
    let s = &sb.json(ANTIGRAVITY_FILE)["mcpServers"]["github"];
    assert_eq!(s["enabledTools"], json!([]));
    let said = lines(&p, "antigravity");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("empty enabledTools")
            && said[0].ends_with("tools may stay more permissive than the profile"),
        "{said:?}"
    );
}

#[test]
fn deny_star_empties_an_exact_allow_list() {
    for (target, file, text) in [
        ("codex", CODEX_FILE, codex_entry(r#"["a"]"#)),
        (
            "gemini-cli",
            GEMINI_FILE,
            json_entry("includeTools", r#"["a"]"#),
        ),
    ] {
        let sb = Sandbox::empty();
        let env = sb.env(Scope::User);
        seed(&sb, file, &text);
        let p = apply(&sb, &profile(&["a"], &["*"]), &[target], &env);
        let back = capture(&[target], &env).profile.mcp_servers["github"].clone();
        assert!(back.tools_allow.is_empty(), "{target}: {back:?}");
        assert_eq!(back.tools_deny, ["*"], "{target}");
        assert!(lines(&p, target).is_empty(), "{target}");
    }
}

#[test]
fn copilot_deny_only_takes_the_tool_out_of_the_entrys_list() {
    for (before, after, count) in [
        (r#"["a", "delete_repo"]"#, json!(["a"]), 1),
        (r#"["delete_repo"]"#, json!([]), 1),
        (r#"["a"]"#, json!(["a"]), 0),
        ("[]", json!([]), 0),
    ] {
        let sb = Sandbox::empty();
        let env = sb.env(Scope::User);
        seed(&sb, COPILOT_FILE, &copilot_entry(before));
        let prof = profile(&[], &["delete_repo"]);
        let p = apply(&sb, &prof, &["copilot"], &env);
        let s = &sb.json(COPILOT_FILE)["mcpServers"]["github"];
        assert_eq!(s["tools"], after, "{before}");
        let said = lines(&p, "copilot");
        assert_eq!(said.len(), count, "{before}: {said:?}");
        assert!(
            said.iter()
                .all(|l| l.ends_with("takes denied tools out of the entry's own allow list")),
            "{said:?}"
        );
        assert!(plan(&prof, &["copilot"], &env).changes.is_empty());
    }
}

/// The plan has a line for `target` containing `what` that says the tool is
/// left more permissive.
#[track_caller]
fn says_looser(p: &Plan, target: &str, what: &str) {
    let said = lines(p, target);
    assert!(
        said.iter().any(|l| l.contains(what)
            && l.ends_with("tools stay more permissive than the profile")),
        "{target}: {what}: {said:?}"
    );
}

fn planned_for(prof: &Profile, target: &str, scope: Scope) -> Plan {
    let sb = Sandbox::empty();
    plan(prof, &[target], &sb.env(scope))
}

#[test]
fn looser_unsupported_targets() {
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
        let p = planned_for(&both(), target, Scope::User);
        says_looser(&p, target, "NO tool restriction");
    }
}

#[test]
fn looser_copilot_project_scope() {
    let p = planned_for(&both(), "copilot", Scope::Project);
    says_looser(&p, "copilot", "NO tool restriction");
}

#[test]
fn looser_claude_code_server_name() {
    let mut prof = both();
    let s = prof.mcp_servers.remove("github").unwrap();
    prof.mcp_servers.insert("git__hub".into(), s);
    let p = planned_for(&prof, "claude-code", Scope::User);
    says_looser(&p, "claude-code", "NO tool restriction");
}

#[test]
fn looser_claude_code_server_name_it_renames() {
    for name in ["my server", "me@host"] {
        let mut prof = both();
        let s = prof.mcp_servers.remove("github").unwrap();
        prof.mcp_servers.insert(name.into(), s);
        let sb = Sandbox::empty();
        let p = apply(&sb, &prof, &["claude-code"], &sb.env(Scope::User));
        says_looser(&p, "claude-code", &format!("MCP server '{name}'"));
        says_looser(&p, "claude-code", "NO tool restriction");
        let settings = sb.path("home/.claude/settings.json");
        let text = std::fs::read_to_string(settings).unwrap_or_default();
        assert!(!text.contains("mcp__"), "{name}: {text}");
    }
}

const HERMES_FILE: &str = "home/.hermes/config.yaml";
const HERMES_NONE: &str = r#"["kitbag-allows-no-tools"]"#;

/// Hermes releases up to v2026.8.19 read `include: []` as no filter.
#[test]
fn hermes_no_tools_is_never_an_empty_include() {
    let prof = profile(&["a"], &["a"]);
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let p = apply(&sb, &prof, &["hermes"], &env);
    let said = lines(&p, "hermes");
    assert!(
        said.iter()
            .any(|l| l.contains("MCP server 'github'")
                && l.contains("no tool of the server is allowed")),
        "{said:?}"
    );
    let text = sb.read(HERMES_FILE);
    assert!(text.contains("kitbag-allows-no-tools"), "{text}");
    assert!(!text.contains("include: []"), "{text}");
    assert!(plan(&prof, &["hermes"], &env).changes.is_empty(), "{text}");
    let back = capture(&["hermes"], &env).profile.mcp_servers["github"].clone();
    assert!(back.tools_allow.is_empty(), "{:?}", back.tools_allow);
    assert_eq!(back.tools_deny, ["a", "*"]);
}

#[test]
fn hermes_no_tools_when_the_users_denial_empties_the_list() {
    let sb = Sandbox::empty();
    seed(
        &sb,
        HERMES_FILE,
        "mcp_servers:\n  github:\n    command: npx\n    args: [-y, server-github]\n    tools:\n      exclude: [a]\n",
    );
    let env = sb.env(Scope::User);
    let prof = profile(&["a"], &[]);
    let p = apply(&sb, &prof, &["hermes"], &env);
    let said = lines(&p, "hermes");
    assert!(
        said.iter()
            .any(|l| l.contains("no tool of the server is allowed")),
        "{said:?}"
    );
    let text = sb.read(HERMES_FILE);
    assert!(text.contains("kitbag-allows-no-tools"), "{text}");
    assert!(plan(&prof, &["hermes"], &env).changes.is_empty(), "{text}");
}

#[test]
fn hermes_adding_to_no_tools_is_said() {
    let sb = Sandbox::empty();
    seed(
        &sb,
        HERMES_FILE,
        &format!(
            "mcp_servers:\n  github:\n    command: npx\n    args: [-y, server-github]\n    tools:\n      include: {HERMES_NONE}\n"
        ),
    );
    let p = plan(&profile(&["a"], &[]), &["hermes"], &sb.env(Scope::User));
    let said = lines(&p, "hermes");
    assert!(
        said.iter()
            .any(|l| l.contains("replaces the allow list the entry had (none)")),
        "{said:?}"
    );
}

/// Hermes releases up to v2026.7.20 match filter entries literally.
#[test]
fn looser_maybe_hermes_deny_glob() {
    let p = planned_for(&profile(&[], &["delete_*"]), "hermes", Scope::User);
    let said = lines(&p, "hermes");
    assert!(
        said.iter().any(|l| l.contains("MCP server 'github'")
            && l.contains("'delete_*' in tools_deny")
            && l.contains("v2026.7.20")
            && l.ends_with("tools may stay more permissive than the profile")),
        "{said:?}"
    );
    let p = planned_for(&profile(&["a"], &["delete_*"]), "hermes", Scope::User);
    assert!(lines(&p, "hermes").is_empty());
}

#[test]
fn looser_no_allow_list() {
    for target in ["claude-code", "roo"] {
        let p = planned_for(&profile(&["a"], &[]), target, Scope::User);
        says_looser(&p, target, "no documented allow list");
    }
}

#[test]
fn looser_allow_list_of_globs_only() {
    for target in ["codex", "gemini-cli", "antigravity", "copilot"] {
        let p = planned_for(&profile(&["get_*"], &[]), target, Scope::User);
        says_looser(&p, target, "tools_allow ('get_*') is not written");
    }
}

#[test]
fn looser_deny_globs() {
    for target in ["codex", "gemini-cli", "antigravity", "roo"] {
        let p = planned_for(&profile(&[], &["delete_*"]), target, Scope::User);
        says_looser(&p, target, "can't express 'delete_*' in tools_deny");
    }
    let p = planned_for(&profile(&[], &["get_?"]), "claude-code", Scope::User);
    says_looser(&p, "claude-code", "can't express 'get_?' in tools_deny");
}

#[test]
fn looser_copilot_deny_without_allow_list() {
    let prof = profile(&[], &["delete_repo"]);
    let p = planned_for(&prof, "copilot", Scope::User);
    says_looser(&p, "copilot", "no documented deny list");
    // The entry allows everything.
    let sb = Sandbox::empty();
    seed(&sb, COPILOT_FILE, &copilot_entry(r#"["*"]"#));
    let p = plan(&prof, &["copilot"], &sb.env(Scope::User));
    says_looser(&p, "copilot", "no documented deny list");
    // --no-overwrite keeps the denied tool in the entry's list.
    let sb = Sandbox::empty();
    seed(&sb, COPILOT_FILE, &copilot_entry(r#"["delete_repo"]"#));
    let mut o = opts(&prof);
    o.overwrite = false;
    let env = sb.env(Scope::User);
    let p = kitbag::engine::plan(&prof, &targets(&["copilot"]), &env, &o).unwrap();
    says_looser(&p, "copilot", "no documented deny list");
    assert!(p.changes.is_empty());
}

#[test]
fn looser_maybe_when_every_allowed_tool_is_denied() {
    let ends = "tools may stay more permissive than the profile";
    let p = planned_for(&profile(&["a"], &["a"]), "antigravity", Scope::User);
    let said = lines(&p, "antigravity");
    assert!(
        said.iter()
            .any(|l| l.contains("every tool in tools_allow") && l.ends_with(ends)),
        "{said:?}"
    );
    let sb = Sandbox::empty();
    seed(
        &sb,
        "home/.gemini/config/mcp_config.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "server-github"], "enabledTools": ["a"]}}}"#,
    );
    let p = plan(
        &profile(&[], &["a"]),
        &["antigravity"],
        &sb.env(Scope::User),
    );
    let said = lines(&p, "antigravity");
    assert!(
        said.iter()
            .any(|l| l.contains("every allowed tool") && l.ends_with(ends)),
        "{said:?}"
    );
}

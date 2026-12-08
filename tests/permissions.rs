//! The `[permissions]` section: each tool's translation, what the plan says
//! about the rest, the way back through capture, and the remote-source filter.

mod common;

use common::*;
use kitbag::adapters::{Level, Scope};
use kitbag::engine::Plan;
use kitbag::model::Profile;
use kitbag::permissions::Permissions;
use kitbag::{policy, profile_io};
use serde_json::json;

fn own(l: &[&str]) -> Vec<String> {
    l.iter().map(|t| t.to_string()).collect()
}

fn profile() -> Profile {
    let mut p = Profile::new("perms");
    p.permissions = Permissions {
        allow: own(&["Bash(npm test:*)", "Read(./docs/**)"]),
        ask: own(&["Bash(git push:*)"]),
        deny: own(&["Bash(rm -rf:*)", "Read(./.env)"]),
    };
    p
}

fn warns(p: &Plan, target: &str, needle: &str) -> Vec<String> {
    p.notes
        .iter()
        .filter(|n| n.target == target && n.level == Level::Warn && n.message.contains(needle))
        .map(|n| n.message.clone())
        .collect()
}

#[test]
fn claude_code_writes_all_three_lists_and_captures_them_back() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    apply(&sb, &profile(), &["claude-code"], &env);
    assert_eq!(
        sb.json("home/.claude/settings.json"),
        json!({"permissions": {
            "allow": ["Bash(npm test:*)", "Read(./docs/**)"],
            "ask": ["Bash(git push:*)"],
            "deny": ["Bash(rm -rf:*)", "Read(./.env)"],
        }})
    );
    assert!(
        plan(&profile(), &["claude-code"], &env).changes.is_empty(),
        "second apply"
    );
    let back = capture(&["claude-code"], &env).profile;
    assert_eq!(back.permissions, profile().permissions);
    assert!(
        !back.settings.contains_key("claude-code"),
        "rules are not kept twice: {:?}",
        back.settings
    );
}

#[test]
fn claude_code_keeps_the_users_own_rules() {
    let sb = Sandbox::empty();
    std::fs::create_dir_all(sb.home().join(".claude")).unwrap();
    std::fs::write(
        sb.path("home/.claude/settings.json"),
        r#"{"permissions": {"allow": ["Bash(ls:*)"], "defaultMode": "plan"}}"#,
    )
    .unwrap();
    let env = sb.env(Scope::User);
    apply(&sb, &profile(), &["claude-code"], &env);
    let s = sb.json("home/.claude/settings.json");
    assert_eq!(
        s["permissions"]["allow"],
        json!(["Bash(ls:*)", "Bash(npm test:*)", "Read(./docs/**)"])
    );
    assert_eq!(s["permissions"]["defaultMode"], "plan");
}

#[test]
fn gemini_cli_writes_tools_allowed_and_exclude_and_says_what_it_cannot_hold() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let p = apply(&sb, &profile(), &["gemini-cli"], &env);
    assert_eq!(
        sb.json("home/.gemini/settings.json"),
        json!({"tools": {
            "allowed": ["run_shell_command(npm test)"],
            "exclude": ["run_shell_command(rm -rf)"],
        }})
    );
    assert_eq!(warns(&p, "gemini-cli", "permissions.ask").len(), 1);
    assert_eq!(warns(&p, "gemini-cli", "Read(./docs/**)").len(), 1);
    assert_eq!(warns(&p, "gemini-cli", "Read(./.env)").len(), 1);
    let back = capture(&["gemini-cli"], &env).profile.permissions;
    assert_eq!(back.allow, ["Bash(npm test:*)"]);
    assert_eq!(back.deny, ["Bash(rm -rf:*)"]);
}

#[test]
fn gemini_cli_does_not_widen_an_exact_allow() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let mut prof = Profile::new("p");
    prof.permissions.allow = own(&["Bash(git status)", "WebFetch"]);
    prof.permissions.deny = own(&["Bash(git push)"]);
    let p = apply(&sb, &prof, &["gemini-cli"], &env);
    assert_eq!(
        sb.json("home/.gemini/settings.json"),
        json!({"tools": {"allowed": ["web_fetch"], "exclude": ["run_shell_command(git push)"]}})
    );
    assert_eq!(warns(&p, "gemini-cli", "Bash(git status)").len(), 1);
}

#[test]
fn codex_writes_a_rules_file_of_its_own() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::User);
    let p = apply(&sb, &profile(), &["codex"], &env);
    assert_eq!(
        sb.read("home/.codex/rules/kitbag.rules"),
        "# Written by kitbag from the permissions of profile \"perms\". Edits are overwritten.\n\
         prefix_rule(pattern = [\"npm\", \"test\"], decision = \"allow\")\n\
         prefix_rule(pattern = [\"git\", \"push\"], decision = \"prompt\")\n\
         prefix_rule(pattern = [\"rm\", \"-rf\"], decision = \"forbidden\")\n"
    );
    assert_eq!(
        warns(&p, "codex", "Codex rules cover shell commands only").len(),
        2
    );
    assert!(
        plan(&profile(), &["codex"], &env).changes.is_empty(),
        "second apply"
    );
}

#[test]
fn project_scope_codex_and_other_tools_warn_instead_of_skipping_silently() {
    let sb = Sandbox::empty();
    let env = sb.env(Scope::Project);
    let p = plan(&profile(), &["codex", "cline"], &env);
    for t in ["codex", "cline"] {
        assert_eq!(warns(&p, t, "permissions unsupported").len(), 1, "{t}");
    }
    let user = sb.env(Scope::User);
    let p = plan(&profile(), &["claude-code", "gemini-cli", "codex"], &user);
    assert!(warns(&p, "claude-code", "permissions unsupported").is_empty());
    assert!(warns(&p, "codex", "permissions unsupported").is_empty());
}

#[test]
fn the_manifest_round_trips_and_rejects_malformed_rules() {
    let sb = Sandbox::empty();
    let dir = sb.path("prof");
    profile_io::save(&profile(), &dir, false).unwrap();
    let text = std::fs::read_to_string(dir.join("kitbag.toml")).unwrap();
    assert!(text.contains("[permissions]"), "{text}");
    assert_eq!(
        profile_io::load(&dir).unwrap().permissions,
        profile().permissions
    );
    let bad = text.replace("Bash(git push:*)", "Bash(git push");
    std::fs::write(dir.join("kitbag.toml"), bad).unwrap();
    let e = profile_io::load(&dir).unwrap_err();
    assert!(format!("{e:?}").contains("permissions.ask"), "{e:?}");
}

#[test]
fn a_remote_profile_loses_its_allow_list_but_keeps_ask_and_deny() {
    let mut p = profile();
    assert!(
        policy::risky_content(&p)
            .iter()
            .any(|r| r.contains("permissions.allow"))
    );
    let dropped = policy::drop_risky_content(&mut p);
    assert!(dropped.iter().any(|d| d.contains("Bash(npm test:*)")));
    assert!(p.permissions.allow.is_empty());
    assert_eq!(p.permissions.ask, ["Bash(git push:*)"]);
    assert_eq!(p.permissions.deny.len(), 2);
}

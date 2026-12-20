//! Adapters added for issue #190: Kilo Code, Qwen Code, JetBrains Junie,
//! Augment, Factory Droid, Warp, Kiro CLI, Kiro IDE and Trae. Each is
//! exercised for capture, apply (idempotent) and undo.

mod common;

use std::fs;

use common::*;
use kitbag::adapters::Scope;
use kitbag::model::{Agent, Command, McpServer, Profile, Rule, Skill, SkillFile};
use kitbag::txn::Store;
use serde_json::{Value, json};

const SKILL: &str =
    "---\nname: pdf-tools\ndescription: Work with PDF files\n---\n\nUse the script.\n";

fn put(sb: &Sandbox, rel: &str, text: &str) {
    let p = sb.path(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn sample() -> Profile {
    let mut p = Profile::new("team");
    p.mcp_servers.insert(
        "github".into(),
        McpServer {
            command: Some("npx".into()),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
            env: [("GITHUB_TOKEN".to_string(), "${GITHUB_TOKEN}".to_string())]
                .into_iter()
                .collect(),
            ..Default::default()
        },
    );
    p.mcp_servers.insert(
        "linear".into(),
        McpServer {
            url: Some("https://mcp.linear.app/mcp".into()),
            headers: [(
                "Authorization".to_string(),
                "Bearer ${LINEAR_API_KEY}".to_string(),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        },
    );
    p.instructions = Some("Use British English.".into());
    p.rules.push(Rule {
        name: "ts".into(),
        description: Some("TypeScript rules".into()),
        globs: vec!["**/*.ts".into()],
        body: "Strict mode.".into(),
        ..Default::default()
    });
    p.commands.push(Command {
        name: "review".into(),
        description: Some("Review the diff".into()),
        body: "Review $ARGUMENTS.".into(),
        ..Default::default()
    });
    p.skills.push(Skill {
        name: "pdf-tools".into(),
        description: Some("Work with PDF files".into()),
        files: vec![SkillFile {
            path: "SKILL.md".into(),
            content: SKILL.as_bytes().to_vec(),
            executable: false,
        }],
        ..Default::default()
    });
    p.agents.push(Agent {
        name: "reviewer".into(),
        description: Some("Reviews code".into()),
        body: "Be thorough.".into(),
        ..Default::default()
    });
    p
}

fn env_with(sb: &Sandbox, scope: Scope) -> kitbag::adapters::Env {
    sb.env_with(
        scope,
        &[
            ("GITHUB_TOKEN", "ghp_FAKEvalue123"),
            ("LINEAR_API_KEY", "lin_FAKEvalue456"),
        ],
    )
}

fn check_undo(sb: &Sandbox, env: &kitbag::adapters::Env, prof: &Profile, id: &str) {
    let ch = plan(prof, &[id], env).changes;
    assert!(
        ch.is_empty(),
        "{id} idempotent: {:?}",
        ch.iter()
            .map(|c| c.path.display().to_string())
            .collect::<Vec<_>>()
    );
    Store::new(sb.state()).undo(None, false).unwrap();
}

fn said(p: &kitbag::engine::Plan, id: &str, what: &str) -> bool {
    p.notes
        .iter()
        .any(|n| n.target == id && n.message.contains(what))
}

// ---------------------------------------------------------------- Kilo

#[test]
fn kilo_capture_user_and_project() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "home/.config/kilo/kilo.jsonc",
        r#"{
          // mine
          "mcp": {
            "github": {"type": "local", "command": ["npx", "-y", "srv"], "environment": {"GITHUB_TOKEN": "ghp_FAKEvalue123"}, "enabled": true},
            "linear": {"type": "remote", "url": "https://mcp.linear.app/mcp", "headers": {"Authorization": "Bearer lin_FAKEvalue456"}}
          }
        }"#,
    );
    put(&sb, "home/.config/kilo/AGENTS.md", "Answer plainly.\n");
    put(&sb, "home/.kilo/rules/ts.md", "Strict mode.\n");
    put(
        &sb,
        "home/.config/kilo/commands/review.md",
        "---\ndescription: Review\n---\nReview it.\n",
    );
    put(&sb, "home/.kilo/skills/pdf-tools/SKILL.md", SKILL);
    put(
        &sb,
        "home/.config/kilo/agents/reviewer.md",
        "---\ndescription: Reviews code\n---\nBe thorough.\n",
    );
    let r = capture(&["kilo"], &sb.env(Scope::User));
    let p = &r.profile;
    assert_eq!(p.mcp_servers["github"].command.as_deref(), Some("npx"));
    assert_eq!(p.mcp_servers["github"].args, ["-y", "srv"]);
    assert_eq!(
        p.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert!(
        p.mcp_servers["linear"].headers["Authorization"].starts_with("Bearer ${LINEAR"),
        "{:?}",
        p.mcp_servers["linear"].headers
    );
    assert_eq!(p.instructions.as_deref(), Some("Answer plainly."));
    assert!(p.rules.iter().any(|r| r.name == "ts"));
    assert!(p.commands.iter().any(|c| c.name == "review"));
    assert!(p.skills.iter().any(|s| s.name == "pdf-tools"));
    assert!(p.agents.iter().any(|a| a.name == "reviewer"));
    assert!(!format!("{p:?}").contains("ghp_FAKEvalue123"));
}

#[test]
fn kilo_apply_user_writes_env_brace_and_undo() {
    let sb = Sandbox::empty();
    let env = env_with(&sb, Scope::User);
    let prof = sample();
    let p = plan(&prof, &["kilo"], &env);
    let cfg = planned(&p, &sb.home().join(".config/kilo/kilo.jsonc")).unwrap();
    assert!(cfg.contains("{env:GITHUB_TOKEN}"), "{cfg}");
    assert!(
        !cfg.contains("ghp_FAKE") && !cfg.contains("lin_FAKE"),
        "{cfg}"
    );
    let v: Value = serde_json::from_str(&cfg).unwrap();
    assert_eq!(v["mcp"]["github"]["type"], "local");
    assert_eq!(
        v["mcp"]["github"]["command"],
        json!(["npx", "-y", "@modelcontextprotocol/server-github"])
    );
    assert_eq!(
        v["mcp"]["github"]["environment"]["GITHUB_TOKEN"],
        "{env:GITHUB_TOKEN}"
    );
    assert_eq!(v["mcp"]["linear"]["type"], "remote");
    assert_eq!(v["mcp"]["linear"]["enabled"], true);
    apply(&sb, &prof, &["kilo"], &env);
    assert!(sb.path("home/.kilo/rules/ts.md").exists());
    assert!(sb.path("home/.config/kilo/commands/review.md").exists());
    assert!(sb.path("home/.kilo/skills/pdf-tools/SKILL.md").exists());
    assert!(sb.path("home/.config/kilo/agents/reviewer.md").exists());
    check_undo(&sb, &env, &prof, "kilo");
    assert!(!sb.path("home/.config/kilo/kilo.jsonc").exists());

    // Project scope: config at the root, references left literal (Kilo does
    // not expand them in an untrusted project config).
    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let p = plan(&prof, &["kilo"], &env);
    let cfg = planned(&p, &dst.project().join("kilo.jsonc")).unwrap();
    assert!(cfg.contains("${GITHUB_TOKEN}"), "{cfg}");
    assert!(!cfg.contains("{env:") && !cfg.contains("ghp_FAKE"), "{cfg}");
    assert!(said(
        &p,
        "kilo",
        "does not expand env references in a project config"
    ));
    apply(&dst, &prof, &["kilo"], &env);
    assert!(
        dst.read("project/AGENTS.md")
            .contains("Use British English.")
    );
    assert!(dst.path("project/.kilo/rules/ts.md").exists());
    check_undo(&dst, &env, &prof, "kilo");
    assert!(!dst.path("project/kilo.jsonc").exists());
}

// ---------------------------------------------------------------- Qwen

#[test]
fn qwen_capture_and_apply() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "home/.qwen/settings.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(&sb, "home/.qwen/QWEN.md", "Answer plainly.\n");
    put(
        &sb,
        "home/.qwen/rules/ts.md",
        "---\ndescription: TS\npaths:\n  - \"**/*.ts\"\n---\nStrict mode.\n",
    );
    put(
        &sb,
        "home/.qwen/commands/review.md",
        "---\ndescription: Review\n---\nReview it.\n",
    );
    put(&sb, "home/.qwen/skills/pdf-tools/SKILL.md", SKILL);
    put(
        &sb,
        "home/.qwen/agents/reviewer.md",
        "---\ndescription: Reviews code\n---\nBe thorough.\n",
    );
    let r = capture(&["qwen-code"], &sb.env(Scope::User));
    assert_eq!(
        r.profile.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert_eq!(r.profile.instructions.as_deref(), Some("Answer plainly."));
    let rule = &r.profile.rules[0];
    assert_eq!(rule.globs, ["**/*.ts"]);
    assert!(r.profile.commands.iter().any(|c| c.name == "review"));
    assert!(r.profile.agents.iter().any(|a| a.name == "reviewer"));

    // Project QWEN.md round trip.
    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p = plan(&prof, &["qwen-code"], &env);
    let settings = planned(&p, &dst.project().join(".qwen/settings.json")).unwrap();
    assert!(settings.contains("${GITHUB_TOKEN}"), "{settings}");
    assert!(!settings.contains("ghp_FAKE"));
    apply(&dst, &prof, &["qwen-code"], &env);
    assert!(dst.path("project/QWEN.md").exists());
    assert!(dst.read("project/.qwen/rules/ts.md").contains("paths"));
    assert!(dst.path("project/.qwen/commands/review.md").exists());
    let back = capture(&["qwen-code"], &env);
    assert_eq!(
        back.profile.instructions.as_deref(),
        Some("Use British English.")
    );
    assert!(
        back.profile
            .rules
            .iter()
            .any(|r| r.name == "ts" && r.globs == ["**/*.ts"])
    );
    check_undo(&dst, &env, &prof, "qwen-code");
    assert!(!dst.path("project/.qwen/settings.json").exists());
}

// ---------------------------------------------------------------- Junie

#[test]
fn junie_capture_apply_and_folded_rules() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "project/.junie/mcp/mcp.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(&sb, "project/.junie/AGENTS.md", "Answer plainly.\n");
    let r = capture(&["junie"], &sb.env(Scope::Project));
    assert_eq!(
        r.profile.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert_eq!(r.profile.instructions.as_deref(), Some("Answer plainly."));

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p = plan(&prof, &["junie"], &env);
    // Junie documents no env expansion in mcp.json: the value is resolved.
    let cfg = planned(&p, &dst.project().join(".junie/mcp/mcp.json")).unwrap();
    assert!(cfg.contains("ghp_FAKEvalue123"), "{cfg}");
    assert!(said(&p, "junie", "can't expand env references"));
    apply(&dst, &prof, &["junie"], &env);
    let agents = dst.read("project/.junie/AGENTS.md");
    assert!(
        agents.contains("Use British English.") && agents.contains("Strict mode."),
        "{agents}"
    );
    assert!(dst.path("project/.junie/commands/review.md").exists());
    assert!(
        dst.path("project/.junie/skills/pdf-tools/SKILL.md")
            .exists()
    );
    assert!(dst.path("project/.junie/agents/reviewer.md").exists());
    let back = capture(&["junie"], &env);
    assert_eq!(
        back.profile.instructions.as_deref(),
        Some("Use British English.")
    );
    assert!(
        back.profile.rules.iter().any(|r| r.name == "ts"),
        "{:?}",
        back.profile.rules
    );
    check_undo(&dst, &env, &prof, "junie");
    assert!(!dst.path("project/.junie/mcp/mcp.json").exists());

    // User scope.
    let dst = Sandbox::empty();
    put(&dst, "home/.junie/AGENTS.md", "Personal.\n");
    let r = capture(&["junie"], &dst.env(Scope::User));
    assert_eq!(r.profile.instructions.as_deref(), Some("Personal."));
}

// ---------------------------------------------------------------- Augment

#[test]
fn augment_capture_apply_and_rules() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "home/.augment/settings.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"]}}, "hooks": {}}"#,
    );
    put(&sb, "home/.augment/rules/ts.md", "Strict mode.\n");
    put(&sb, "home/.augment/commands/review.md", "Review it.\n");
    let r = capture(&["augment"], &sb.env(Scope::User));
    assert!(r.profile.mcp_servers.contains_key("github"));
    assert!(r.profile.rules.iter().any(|x| x.name == "ts"));
    assert!(r.profile.commands.iter().any(|c| c.name == "review"));

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p = plan(&prof, &["augment"], &env);
    let settings = planned(&p, &dst.project().join(".augment/settings.json")).unwrap();
    assert!(settings.contains("${GITHUB_TOKEN}"), "{settings}");
    assert!(!settings.contains("ghp_FAKE"));
    apply(&dst, &prof, &["augment"], &env);
    let rule = dst.read("project/.augment/rules/ts.md");
    assert!(rule.contains("type: agent_requested"), "{rule}");
    assert!(
        dst.read("project/.augment/rules/kitbag.md")
            .contains("Use British English.")
    );
    assert!(dst.path("project/.augment/commands/review.md").exists());
    assert!(
        dst.path("project/.augment/skills/pdf-tools/SKILL.md")
            .exists()
    );
    assert!(dst.path("project/.augment/agents/reviewer.md").exists());
    let back = capture(&["augment"], &env);
    assert_eq!(
        back.profile.instructions.as_deref(),
        Some("Use British English.")
    );
    assert!(
        back.profile
            .rules
            .iter()
            .any(|r| r.name == "ts" && r.always_apply == Some(false)),
        "{:?}",
        back.profile.rules
    );
    check_undo(&dst, &env, &prof, "augment");
    assert!(!dst.path("project/.augment/settings.json").exists());
}

// ---------------------------------------------------------------- Factory

#[test]
fn factory_capture_apply_and_undo() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "project/.factory/mcp.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(&sb, "project/AGENTS.md", "Answer plainly.\n");
    put(
        &sb,
        "project/.factory/rules/ts.md",
        "_Applies when working with files matching: `**/*.ts`_\n\nStrict mode.\n",
    );
    put(
        &sb,
        "project/.factory/droids/reviewer.md",
        "---\nname: reviewer\ndescription: Reviews code\n---\nBe thorough.\n",
    );
    let r = capture(&["factory-droid"], &sb.env(Scope::Project));
    assert_eq!(
        r.profile.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert!(
        r.profile
            .rules
            .iter()
            .any(|x| x.name == "ts" && x.globs == ["**/*.ts"]),
        "{:?}",
        r.profile.rules
    );
    assert!(r.profile.agents.iter().any(|a| a.name == "reviewer"));

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p = plan(&prof, &["factory-droid"], &env);
    let cfg = planned(&p, &dst.project().join(".factory/mcp.json")).unwrap();
    assert!(
        cfg.contains("${GITHUB_TOKEN}") && !cfg.contains("ghp_FAKE"),
        "{cfg}"
    );
    apply(&dst, &prof, &["factory-droid"], &env);
    assert!(
        dst.read("project/AGENTS.md")
            .contains("Use British English.")
    );
    assert!(dst.path("project/.factory/rules/ts.md").exists());
    assert!(dst.path("project/.factory/commands/review.md").exists());
    assert!(
        dst.path("project/.factory/skills/pdf-tools/SKILL.md")
            .exists()
    );
    assert!(dst.path("project/.factory/droids/reviewer.md").exists());
    check_undo(&dst, &env, &prof, "factory-droid");
    assert!(!dst.path("project/.factory/mcp.json").exists());

    // User scope: rules folded into ~/.factory/AGENTS.md.
    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::User);
    apply(&dst, &prof, &["factory-droid"], &env);
    assert!(dst.read("home/.factory/AGENTS.md").contains("Strict mode."));
    assert!(!dst.path("home/.factory/rules").exists());
    let back = capture(&["factory-droid"], &env);
    assert!(
        back.profile.rules.iter().any(|r| r.name == "ts"),
        "{:?}",
        back.profile.rules
    );
}

// ---------------------------------------------------------------- Warp

#[test]
fn warp_capture_apply_and_commands_as_skills() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "home/.warp/.mcp.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "working_directory": "tools", "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(&sb, "home/.agents/AGENTS.md", "Answer plainly.\n");
    put(&sb, "home/.warp/skills/pdf-tools/SKILL.md", SKILL);
    let r = capture(&["warp"], &sb.env(Scope::User));
    assert_eq!(
        r.profile.mcp_servers["github"].cwd.as_deref(),
        Some("tools")
    );
    assert_eq!(r.profile.instructions.as_deref(), Some("Answer plainly."));
    assert!(r.profile.skills.iter().any(|s| s.name == "pdf-tools"));

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::User);
    let mut prof = sample();
    prof.mcp_servers.get_mut("github").unwrap().cwd = Some("tools".into());
    let p = plan(&prof, &["warp"], &env);
    let cfg = planned(&p, &dst.home().join(".warp/.mcp.json")).unwrap();
    assert!(cfg.contains("\"working_directory\": \"tools\""), "{cfg}");
    assert!(
        cfg.contains("${GITHUB_TOKEN}") && !cfg.contains("ghp_FAKE"),
        "{cfg}"
    );
    apply(&dst, &prof, &["warp"], &env);
    assert!(dst.read("home/.agents/AGENTS.md").contains("Strict mode."));
    // The command became a skill; there is no commands folder.
    assert!(dst.path("home/.warp/skills/review/SKILL.md").exists());
    assert!(dst.path("home/.warp/skills/pdf-tools/SKILL.md").exists());
    assert!(!dst.path("home/.warp/commands").exists());
    assert!(!dst.path("home/.warp/agents").exists());
    check_undo(&dst, &env, &prof, "warp");
    assert!(!dst.path("home/.warp/.mcp.json").exists());
}

// ---------------------------------------------------------------- Kiro

#[test]
fn kiro_cli_capture_json_agents_and_apply() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "project/.kiro/settings/mcp.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(
        &sb,
        "project/.kiro/steering/product.md",
        "Answer plainly.\n",
    );
    put(
        &sb,
        "project/.kiro/steering/ts.md",
        "---\ninclusion: fileMatch\nfileMatchPattern: \"**/*.ts\"\n---\nStrict mode.\n",
    );
    put(&sb, "project/.kiro/prompts/review.md", "Review it.\n");
    put(&sb, "project/.kiro/skills/pdf-tools/SKILL.md", SKILL);
    put(
        &sb,
        "project/.kiro/agents/reviewer.json",
        "{\n  \"name\": \"reviewer\",\n  \"description\": \"Reviews code\",\n  \"prompt\": \"Be thorough.\"\n}\n",
    );
    let r = capture(&["kiro-cli"], &sb.env(Scope::Project));
    let p = &r.profile;
    assert_eq!(
        p.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert_eq!(p.instructions.as_deref(), Some("Answer plainly."));
    assert!(
        p.rules
            .iter()
            .any(|x| x.name == "ts" && x.globs == ["**/*.ts"]),
        "{:?}",
        p.rules
    );
    assert!(p.commands.iter().any(|c| c.name == "review"));
    assert!(
        p.agents
            .iter()
            .any(|a| a.name == "reviewer" && a.body == "Be thorough."),
        "{:?}",
        p.agents
    );

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p2 = plan(&prof, &["kiro-cli"], &env);
    let cfg = planned(&p2, &dst.project().join(".kiro/settings/mcp.json")).unwrap();
    assert!(
        cfg.contains("${GITHUB_TOKEN}") && !cfg.contains("ghp_FAKE"),
        "{cfg}"
    );
    apply(&dst, &prof, &["kiro-cli"], &env);
    assert!(
        dst.read("project/.kiro/steering/product.md")
            .contains("Use British English.")
    );
    let rule = dst.read("project/.kiro/steering/ts.md");
    assert!(
        rule.contains("inclusion: fileMatch") && rule.contains("**/*.ts"),
        "{rule}"
    );
    assert!(dst.path("project/.kiro/prompts/review.md").exists());
    let agent: Value =
        serde_json::from_str(&dst.read("project/.kiro/agents/reviewer.json")).unwrap();
    assert_eq!(agent["prompt"], "Be thorough.");
    assert_eq!(agent["name"], "reviewer");
    let back = capture(&["kiro-cli"], &env);
    assert!(
        back.profile
            .agents
            .iter()
            .any(|a| a.name == "reviewer" && a.body == "Be thorough.")
    );
    check_undo(&dst, &env, &prof, "kiro-cli");
    assert!(!dst.path("project/.kiro/settings/mcp.json").exists());
}

#[test]
fn kiro_ide_capture_markdown_agents_and_apply() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "project/.kiro/agents/reviewer.md",
        "---\nname: reviewer\ndescription: Reviews code\n---\nBe thorough.\n",
    );
    put(
        &sb,
        "project/.kiro/steering/ts.md",
        "---\ninclusion: manual\n---\nStrict mode.\n",
    );
    let r = capture(&["kiro-ide"], &sb.env(Scope::Project));
    assert!(r.profile.agents.iter().any(|a| a.name == "reviewer"));
    assert!(
        r.profile
            .rules
            .iter()
            .any(|x| x.name == "ts" && x.always_apply == Some(false)),
        "{:?}",
        r.profile.rules
    );

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    apply(&dst, &prof, &["kiro-ide"], &env);
    assert!(dst.path("project/.kiro/agents/reviewer.md").exists());
    assert!(!dst.path("project/.kiro/agents/reviewer.json").exists());
    assert!(
        dst.read("project/.kiro/steering/ts.md")
            .contains("inclusion: fileMatch")
    );
    check_undo(&dst, &env, &prof, "kiro-ide");

    // KIRO_HOME moves only the CLI's user config, not the IDE's.
    let dst = Sandbox::empty();
    let home = dst.path("kiro-home");
    let mut env = dst.env(Scope::User);
    env.locations
        .insert("KIRO_HOME".into(), home.to_string_lossy().into_owned());
    let prof = sample();
    let cli = plan(&prof, &["kiro-cli"], &env);
    assert!(
        planned(&cli, &home.join("settings/mcp.json")).is_some(),
        "{:?}",
        cli.changes.iter().map(|c| &c.path).collect::<Vec<_>>()
    );
    let ide = plan(&prof, &["kiro-ide"], &env);
    assert!(planned(&ide, &dst.home().join(".kiro/settings/mcp.json")).is_some());
    assert!(planned(&ide, &home.join("settings/mcp.json")).is_none());
}

// ---------------------------------------------------------------- Trae

#[test]
fn trae_capture_apply_and_undo() {
    let sb = Sandbox::empty();
    put(
        &sb,
        "project/.trae/mcp.json",
        r#"{"mcpServers": {"github": {"command": "npx", "args": ["-y", "srv"], "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#,
    );
    put(
        &sb,
        "project/.trae/rules/ts.md",
        "---\ndescription: TS\nglobs: \"**/*.ts\"\nalwaysApply: false\n---\nStrict mode.\n",
    );
    put(
        &sb,
        "project/.trae/commands/review.md",
        "---\nname: review\ndescription: Review\n---\nReview it.\n",
    );
    put(&sb, "project/.trae/skills/pdf-tools/SKILL.md", SKILL);
    put(
        &sb,
        "project/.trae/agents/reviewer.md",
        "---\nname: reviewer\ndescription: Reviews code\n---\nBe thorough.\n",
    );
    let r = capture(&["trae"], &sb.env(Scope::Project));
    let p = &r.profile;
    assert_eq!(
        p.mcp_servers["github"].env["GITHUB_TOKEN"],
        "${GITHUB_TOKEN}"
    );
    assert!(
        p.rules
            .iter()
            .any(|x| x.name == "ts" && x.globs == ["**/*.ts"]),
        "{:?}",
        p.rules
    );
    assert!(p.commands.iter().any(|c| c.name == "review"));
    assert!(p.agents.iter().any(|a| a.name == "reviewer"));

    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::Project);
    let prof = sample();
    let p2 = plan(&prof, &["trae"], &env);
    // Trae expands only ${workspaceFolder}: the secret is resolved.
    let cfg = planned(&p2, &dst.project().join(".trae/mcp.json")).unwrap();
    assert!(cfg.contains("ghp_FAKEvalue123"), "{cfg}");
    assert!(said(&p2, "trae", "can't expand env references"));
    apply(&dst, &prof, &["trae"], &env);
    assert!(
        dst.read("project/.trae/rules/kitbag-instructions.md")
            .contains("Use British English.")
    );
    let rule = dst.read("project/.trae/rules/ts.md");
    assert!(
        rule.contains("globs: **/*.ts") || rule.contains("**/*.ts"),
        "{rule}"
    );
    assert!(dst.path("project/.trae/commands/review.md").exists());
    assert!(dst.path("project/.trae/agents/reviewer.md").exists());
    // A second apply is up to date on the files kitbag owns; the resolved
    // secret is left as the file has it (no churn).
    assert!(plan(&prof, &["trae"], &env).changes.is_empty());
    let back = capture(&["trae"], &env);
    assert_eq!(
        back.profile.instructions.as_deref(),
        Some("Use British English.")
    );
    check_undo(&dst, &env, &prof, "trae");
    assert!(!dst.path("project/.trae/mcp.json").exists());

    // User scope: rules and skills, no MCP file, no agents.
    let dst = Sandbox::empty();
    let env = env_with(&dst, Scope::User);
    let p3 = apply(&dst, &prof, &["trae"], &env);
    assert!(said(&p3, "trae", "no user-level MCP file"));
    assert!(!dst.path("home/.trae/mcp.json").exists());
    assert!(dst.path("home/.trae/user_rules/ts.md").exists());
    assert!(!dst.path("home/.trae/agents").exists());
}

#[test]
fn new_targets_are_listed() {
    let sb = Sandbox::empty();
    let out = sb.cli().args(["list-targets", "--json"]).output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let ids: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    for id in [
        "kilo",
        "qwen-code",
        "junie",
        "augment",
        "factory-droid",
        "warp",
        "kiro-cli",
        "kiro-ide",
        "trae",
    ] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
}

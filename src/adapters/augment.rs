//! Augment (Auggie CLI): MCP servers, instructions, rules, commands,
//! skills and agents.
//!
//! * MCP: `mcpServers` in `.augment/settings.json` (project) and
//!   `~/.augment/settings.json` (user), merged into the shared settings file
//!   Auggie also keeps hooks and permissions in. Auggie expands `${VAR}` in
//!   settings, so references are written `${VAR}` and defaults resolved now.
//!   The gitignored `.augment/settings.local.json` overlay is read on capture
//!   at project scope (it wins over the committed file for a server of the
//!   same name) and never written.
//! * Instructions: a managed block in `.augment/rules/kitbag.md` (and
//!   `~/.augment/rules/kitbag.md` at user scope), a file of its own among the
//!   rules Auggie loads; capture also reads the legacy `.augment-guidelines`
//!   at the project root.
//! * Rules: `.augment/rules/*.md` and `~/.augment/rules/*.md` with `type`
//!   frontmatter (`always_apply`, `manual`, `agent_requested`). At user scope
//!   Auggie forces rules to always apply and ignores the type, so plain
//!   bodies are written there. A file-scoped (globs) rule becomes
//!   `agent_requested` at project scope, with a warning that the globs are
//!   not carried.
//! * Commands: `.augment/commands/*.md` and `~/.augment/commands/*.md`.
//! * Skills: `.augment/skills/<name>/SKILL.md` and `~/.augment/skills/<name>/SKILL.md`.
//! * Agents: `.augment/agents/*.md` and `~/.augment/agents/*.md`.
//!
//! Docs: <https://docs.augmentcode.com/cli/config>,
//! <https://docs.augmentcode.com/cli/subagents>

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    AgentName, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    render_server, server_entries, server_from_json, servers_for, skill_name_mismatch,
    skill_with_required_frontmatter, write_agent, write_command, write_instructions, write_rule,
    write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::frontmatter;
use crate::model::{Profile, Rule, RuleMode, Transport};
use crate::profile_io::{command_from_markdown, command_to_markdown, rule_from_markdown};
use crate::secrets::RefStyle;

const ID: &str = "augment";
const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const AGENT_KEYS: &[&str] = &["model", "tools", "color"];
const INSTRUCTIONS_FILE: &str = "kitbag.md";

pub struct Augment;

fn base(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".augment"),
        Scope::Project => env.project.join(".augment"),
    }
}

struct Paths {
    settings: PathBuf,
    local_settings: Option<PathBuf>,
    instructions: PathBuf,
    rules: PathBuf,
    commands: PathBuf,
    skills: PathBuf,
    agents: PathBuf,
}

fn paths(env: &Env) -> Paths {
    let b = base(env);
    Paths {
        settings: b.join("settings.json"),
        local_settings: (env.scope == Scope::Project).then(|| b.join("settings.local.json")),
        instructions: b.join("rules").join(INSTRUCTIONS_FILE),
        rules: b.join("rules"),
        commands: b.join("commands"),
        skills: b.join("skills"),
        agents: b.join("agents"),
    }
}

/// A captured Augment rule file as a profile rule.
fn rule_from_augment(name: &str, text: &str) -> Rule {
    let mut r = rule_from_markdown(name, text);
    let doc = frontmatter::parse(text);
    match doc.data.get("type").and_then(Value::as_str) {
        Some("manual") | Some("agent_requested") => {
            if r.always_apply.is_none() && r.globs.is_empty() {
                r.always_apply = Some(false);
            }
        }
        _ => {}
    }
    // Augment's `type` and `description`: keep the description (on-demand
    // rules need it), drop nothing else the markdown reader already handled.
    r
}

/// A profile rule as an Augment rule file. At user scope Auggie ignores the
/// type, so a plain body is written.
fn augment_rule(r: &Rule, scope: Scope) -> String {
    if scope == Scope::User {
        return format!("{}\n", r.body.trim());
    }
    let ty = match r.mode() {
        RuleMode::Always => "always_apply",
        RuleMode::OnDemand | RuleMode::Globs => "agent_requested",
    };
    frontmatter::render(
        &[
            ("type", json!(ty)),
            ("description", frontmatter::opt(&r.description)),
        ],
        &r.body,
    )
}

impl Adapter for Augment {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Augment"
    }
    fn docs(&self) -> &'static str {
        "https://docs.augmentcode.com/cli/config"
    }
    fn scopes(&self) -> &'static [Scope] {
        &[Scope::User, Scope::Project]
    }
    fn support(&self, _scope: Scope) -> [(Feature, Support); 8] {
        Feature::ALL.map(|f| {
            let s = match f {
                Feature::Mcp
                | Feature::Instructions
                | Feature::Rules
                | Feature::Commands
                | Feature::Skills
                | Feature::Agents => Support::Native,
                _ => Support::None,
            };
            (f, s)
        })
    }

    fn locations(&self, env: &Env) -> Vec<(&'static str, PathBuf)> {
        let p = paths(env);
        vec![
            ("mcp", p.settings),
            ("instructions", p.instructions),
            ("rules", p.rules),
            ("commands", p.commands),
            ("skills", p.skills),
            ("agents", p.agents),
        ]
    }

    fn detect(&self, env: &Env) -> bool {
        base(env).is_dir()
    }

    fn capture(&self, env: &Env) -> Result<Captured> {
        let mut cap = Captured::for_env(env);
        let p = paths(env);
        let mut files = vec![p.settings.clone()];
        if let Some(local) = &p.local_settings {
            files.push(local.clone());
        }
        for file in &files {
            let Some(text) = cap.read_config(file, ID)? else {
                continue;
            };
            cap.sources.push(file.clone());
            let doc = parse_value(Some(&text), file)?;
            for (name, def) in
                server_entries(&mut cap, ID, file, "mcpServers", doc.get("mcpServers"))
            {
                if cap.profile.mcp_servers.contains_key(name) {
                    continue;
                }
                let mut s = server_from_json(def);
                match def.get("type").and_then(Value::as_str) {
                    Some("sse") => s.transport = Some(Transport::Sse),
                    Some("http") | Some("streamable-http") | Some("streamableHttp") => {
                        s.transport = Some(Transport::Http)
                    }
                    Some("stdio") | None => {}
                    Some(other) => {
                        cap.warn(
                            ID,
                            format!("skipped MCP server '{name}': unknown type '{other}'"),
                        );
                        continue;
                    }
                }
                import_server(&mut cap, ID, name, s, false);
            }
        }
        capture_md_files(
            &mut cap,
            &p.rules,
            ".md",
            false,
            Some(&p.instructions),
            ID,
            &mut |cap, name, text, path| {
                cap.sources.push(path.to_path_buf());
                if cap.profile.rules.iter().any(|r| r.name == name) || name == "kitbag" {
                    return;
                }
                cap.rule_files.push((name.to_string(), path.to_path_buf()));
                add_rule(cap, rule_from_augment(name, text), ID);
            },
        )?;
        capture_md_files(
            &mut cap,
            &p.commands,
            ".md",
            true,
            None,
            ID,
            &mut |cap, name, text, path| {
                cap.sources.push(path.to_path_buf());
                super::common::add_command(cap, command_from_markdown(name, text), ID);
            },
        )?;
        capture_skills_dir(&mut cap, &p.skills, ID)?;
        capture_agent_dir(&mut cap, &p.agents, None, ID, "an agent")?;
        capture_instructions(&mut cap, &p.instructions, ID)?;
        if env.scope == Scope::Project {
            let legacy = env.project.join(".augment-guidelines");
            if legacy.is_file() {
                capture_instructions(&mut cap, &legacy, ID)?;
            }
        }
        Ok(cap)
    }

    fn apply(
        &self,
        profile: &Profile,
        env: &Env,
        opts: &ApplyOptions,
        work: &mut Work,
    ) -> Result<()> {
        let p = paths(env);
        let mut servers = Vec::new();
        for (name, s) in servers_for(profile, ID, work, false) {
            let rendered = render_server(s, RefStyle::DollarPlain, env, work);
            let mut def = Map::new();
            if rendered.transport() == Transport::Stdio {
                def.insert("command".into(), json!(rendered.command));
                if !rendered.args.is_empty() {
                    def.insert("args".into(), json!(rendered.args));
                }
                if !rendered.env.is_empty() {
                    def.insert("env".into(), json!(rendered.env));
                }
                if let Some(cwd) = &rendered.cwd {
                    def.insert("cwd".into(), json!(cwd));
                }
            } else {
                def.insert("url".into(), json!(rendered.url));
                let kind = if rendered.transport() == Transport::Sse {
                    "sse"
                } else {
                    "streamable-http"
                };
                def.insert("type".into(), json!(kind));
                if !rendered.headers.is_empty() {
                    def.insert("headers".into(), json!(rendered.headers));
                }
                if s.cwd.is_some() {
                    work.warn(ID, format!("MCP server '{name}': 'cwd' only applies to local servers and was dropped"));
                }
            }
            servers.push((name.clone(), Value::Object(def)));
        }
        merge_json_servers(
            work,
            &p.settings,
            &["mcpServers"],
            &servers,
            MANAGED_KEYS,
            opts,
            ID,
        )?;

        write_instructions(work, &p.instructions, profile, opts, false, ID)?;
        for r in &profile.rules {
            let file = format!("{}.md", r.name);
            if file == INSTRUCTIONS_FILE {
                work.warn(
                    ID,
                    format!(
                        "rule '{}' skipped: its file is where kitbag writes the instructions",
                        r.name
                    ),
                );
                continue;
            }
            match r.mode() {
                RuleMode::Globs => work.info(
                    ID,
                    format!("rule '{}' has globs; Augment rules have no globs, so it is written as agent_requested (it applies when its description matches) at project scope", r.name),
                ),
                RuleMode::OnDemand if env.scope == Scope::User => work.info(
                    ID,
                    format!("rule '{}' is on-demand; Augment forces user rules to always apply, so it is written plain", r.name),
                ),
                _ => {}
            }
            if r.mode() != RuleMode::Always
                && env.scope == Scope::Project
                && r.description.is_none()
            {
                work.warn(
                    ID,
                    format!("rule '{}' has no description; Augment's agent_requested rules need one, so it may never be picked", r.name),
                );
            }
            let path = p.rules.join(&file);
            write_rule(
                work,
                &path,
                augment_rule(r, env.scope).as_bytes(),
                opts,
                ID,
                &r.name,
            )?;
        }
        for c in &profile.commands {
            let path = p.commands.join(format!("{}.md", c.name));
            write_command(
                work,
                &path,
                command_to_markdown(c, true).as_bytes(),
                opts,
                ID,
                &c.name,
            )?;
        }
        for s in &profile.skills {
            let s = skill_with_required_frontmatter(s);
            if let Some(w) = skill_name_mismatch(&s) {
                work.warn(ID, w);
            }
            write_skill(work, &p.skills.join(&s.name), &s, opts, ID)?;
        }
        for a in &profile.agents {
            let (text, dropped) = documented_agent(a, AgentName::Optional, AGENT_KEYS, |_, _| true);
            note_agent_keys(work, ID, "Augment", a, &dropped);
            let path = p.agents.join(format!("{}.md", a.name));
            write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
        }
        if profile.settings.contains_key(ID) {
            work.info(
                ID,
                "kitbag doesn't manage Augment settings; settings.augment was not applied",
            );
        }
        Ok(())
    }
}

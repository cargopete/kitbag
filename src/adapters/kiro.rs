//! Kiro CLI (`kiro-cli`) and Kiro IDE (`kiro-ide`): two products whose
//! configuration formats diverge mainly in their subagents, so kitbag has
//! an adapter for each and they share everything else here.
//!
//! * MCP: `mcpServers` in `.kiro/settings/mcp.json` (project) and
//!   `~/.kiro/settings/mcp.json` (user; the CLI also honours `KIRO_HOME`,
//!   which then replaces `~/.kiro`). Kiro expands `${VAR}` in its MCP
//!   config, so references are written `${VAR}` and defaults resolved now.
//! * Instructions and rules (steering): `.kiro/steering/*.md` in a project
//!   and `~/.kiro/steering/*.md` at user scope. The instructions go to
//!   `steering/product.md` at both scopes; other steering files are the
//!   profile's rules, with `inclusion: fileMatch` + `fileMatchPattern` for
//!   a file-scoped rule and `inclusion: manual` for an on-demand one. A
//!   rule the profile always applies is written plain (Kiro's default).
//! * Commands: `.kiro/prompts/*.md` and `~/.kiro/prompts/*.md`.
//! * Skills: `.kiro/skills/<name>/SKILL.md` and `~/.kiro/skills/<name>/SKILL.md`.
//! * Agents: the CLI reads JSON agent configs,
//!   `.kiro/agents/<name>.json` (`name`, `description`, `prompt`, plus the
//!   agent's other frontmatter keys); the IDE reads markdown agents,
//!   `.kiro/agents/*.md` with `name`/`description` frontmatter.
//!
//! Docs: <https://kiro.dev/docs/mcp/configuration/>,
//! <https://kiro.dev/docs/steering/>

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    AgentName, add_agent, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    read_text_item, render_server, server_entries, server_from_json, servers_for,
    skill_name_mismatch, skill_with_required_frontmatter, str_of, write_agent, write_command,
    write_instructions, write_rule, write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::frontmatter;
use crate::model::{Agent, Profile, Rule, RuleMode, Transport, is_valid_name};
use crate::profile_io::{command_from_markdown, command_to_markdown, rule_from_markdown};
use crate::secrets::RefStyle;

const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const STEERING_FILE: &str = "product.md";

#[derive(Clone, Copy)]
pub struct KiroCli;
#[derive(Clone, Copy)]
pub struct KiroIde;

/// What differs between the two Kiro products.
struct Kind {
    id: &'static str,
    name: &'static str,
    docs: &'static str,
    /// CLI agents are JSON files; IDE agents are markdown.
    cli_agents: bool,
    /// Only the CLI honours `KIRO_HOME`.
    honour_kiro_home: bool,
}

const CLI: Kind = Kind {
    id: "kiro-cli",
    name: "Kiro CLI",
    docs: "https://kiro.dev/docs/mcp/configuration/",
    cli_agents: true,
    honour_kiro_home: true,
};
const IDE: Kind = Kind {
    id: "kiro-ide",
    name: "Kiro IDE",
    docs: "https://kiro.dev/docs/mcp/configuration/",
    cli_agents: false,
    honour_kiro_home: false,
};

/// The `.kiro` directory of a scope (or `KIRO_HOME` for the CLI at user scope).
fn kiro_dir(env: &Env, kind: &Kind) -> PathBuf {
    match env.scope {
        Scope::Project => env.project.join(".kiro"),
        Scope::User => {
            if kind.honour_kiro_home
                && let Some(home) = env.location_var("KIRO_HOME")
                && home.is_absolute()
            {
                return home;
            }
            env.home.join(".kiro")
        }
    }
}

struct Paths {
    mcp: PathBuf,
    steering: PathBuf,
    instructions: PathBuf,
    commands: PathBuf,
    skills: PathBuf,
    agents: PathBuf,
}

fn paths(env: &Env, kind: &Kind) -> Paths {
    let b = kiro_dir(env, kind);
    Paths {
        mcp: b.join("settings").join("mcp.json"),
        steering: b.join("steering"),
        instructions: b.join("steering").join(STEERING_FILE),
        commands: b.join("prompts"),
        skills: b.join("skills"),
        agents: b.join("agents"),
    }
}

/// A captured steering file as a profile rule.
fn rule_from_kiro(name: &str, text: &str) -> Rule {
    let mut r = rule_from_markdown(name, text);
    let doc = frontmatter::parse(text);
    match doc.data.get("inclusion").and_then(Value::as_str) {
        Some("manual") => {
            if r.globs.is_empty() {
                r.always_apply = Some(false);
            }
        }
        Some("fileMatch") => {
            let p = doc.data.get("fileMatchPattern");
            r.globs = frontmatter::glob_list(p);
        }
        Some("auto") => {
            if r.globs.is_empty() {
                r.always_apply = Some(false);
            }
        }
        _ => {}
    }
    r
}

/// A profile rule as a steering file.
fn kiro_rule(r: &Rule) -> String {
    match r.mode() {
        RuleMode::Globs => {
            let pattern = if r.globs.len() == 1 {
                json!(r.globs[0])
            } else {
                json!(r.globs)
            };
            frontmatter::render(
                &[
                    ("inclusion", json!("fileMatch")),
                    ("fileMatchPattern", pattern),
                ],
                &r.body,
            )
        }
        RuleMode::OnDemand => frontmatter::render(&[("inclusion", json!("manual"))], &r.body),
        RuleMode::Always => format!("{}\n", r.body.trim()),
    }
}

struct Kiro(Kind);

impl Adapter for Kiro {
    fn id(&self) -> &'static str {
        self.0.id
    }
    fn name(&self) -> &'static str {
        self.0.name
    }
    fn docs(&self) -> &'static str {
        self.0.docs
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
        let p = paths(env, &self.0);
        vec![
            ("mcp", p.mcp),
            ("instructions", p.instructions.clone()),
            ("rules", p.steering),
            ("commands", p.commands),
            ("skills", p.skills),
            ("agents", p.agents),
        ]
    }

    fn detect(&self, env: &Env) -> bool {
        kiro_dir(env, &self.0).is_dir()
    }

    fn capture(&self, env: &Env) -> Result<Captured> {
        let kind = &self.0;
        let id = kind.id;
        let mut cap = Captured::for_env(env);
        let p = paths(env, kind);
        if let Some(text) = cap.read_config(&p.mcp, id)? {
            cap.sources.push(p.mcp.clone());
            let doc = parse_value(Some(&text), &p.mcp)?;
            for (name, def) in
                server_entries(&mut cap, id, &p.mcp, "mcpServers", doc.get("mcpServers"))
            {
                let mut s = server_from_json(def);
                match def.get("type").and_then(Value::as_str) {
                    Some("sse") => s.transport = Some(Transport::Sse),
                    Some("http") | Some("streamable-http") | Some("streamableHttp") => {
                        s.transport = Some(Transport::Http)
                    }
                    Some("stdio") | None => {}
                    Some(other) => {
                        cap.warn(
                            id,
                            format!("skipped MCP server '{name}': unknown type '{other}'"),
                        );
                        continue;
                    }
                }
                import_server(&mut cap, id, name, s, false);
            }
        }
        capture_md_files(
            &mut cap,
            &p.steering,
            ".md",
            false,
            Some(&p.instructions),
            id,
            &mut |cap, name, text, path| {
                cap.sources.push(path.to_path_buf());
                if cap.profile.rules.iter().any(|r| r.name == name) {
                    return;
                }
                cap.rule_files.push((name.to_string(), path.to_path_buf()));
                add_rule(cap, rule_from_kiro(name, text), id);
            },
        )?;
        capture_md_files(
            &mut cap,
            &p.commands,
            ".md",
            true,
            None,
            id,
            &mut |cap, name, text, path| {
                cap.sources.push(path.to_path_buf());
                super::common::add_command(cap, command_from_markdown(name, text), id);
            },
        )?;
        capture_skills_dir(&mut cap, &p.skills, id)?;
        if kind.cli_agents {
            capture_cli_agents(&mut cap, &p.agents, id)?;
        } else {
            capture_agent_dir(&mut cap, &p.agents, None, id, "an agent")?;
        }
        capture_instructions(&mut cap, &p.instructions, id)?;
        Ok(cap)
    }

    fn apply(
        &self,
        profile: &Profile,
        env: &Env,
        opts: &ApplyOptions,
        work: &mut Work,
    ) -> Result<()> {
        let kind = &self.0;
        let id = kind.id;
        let p = paths(env, kind);
        let mut servers = Vec::new();
        for (name, s) in servers_for(profile, id, work, false) {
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
                let kind_t = if rendered.transport() == Transport::Sse {
                    "sse"
                } else {
                    "streamable-http"
                };
                def.insert("type".into(), json!(kind_t));
                if !rendered.headers.is_empty() {
                    def.insert("headers".into(), json!(rendered.headers));
                }
                if s.cwd.is_some() {
                    work.warn(id, format!("MCP server '{name}': 'cwd' only applies to local servers and was dropped"));
                }
            }
            servers.push((name.clone(), Value::Object(def)));
        }
        merge_json_servers(
            work,
            &p.mcp,
            &["mcpServers"],
            &servers,
            MANAGED_KEYS,
            opts,
            id,
        )?;

        let without_rules = Profile {
            rules: Vec::new(),
            ..profile.clone()
        };
        write_instructions(work, &p.instructions, &without_rules, opts, false, id)?;
        for r in &profile.rules {
            let file = format!("{}.md", r.name);
            if file == STEERING_FILE {
                work.warn(
                    id,
                    format!(
                        "rule '{}' skipped: its file is where kitbag writes the instructions",
                        r.name
                    ),
                );
                continue;
            }
            let path = p.steering.join(&file);
            write_rule(work, &path, kiro_rule(r).as_bytes(), opts, id, &r.name)?;
        }
        for c in &profile.commands {
            let path = p.commands.join(format!("{}.md", c.name));
            write_command(
                work,
                &path,
                command_to_markdown(c, true).as_bytes(),
                opts,
                id,
                &c.name,
            )?;
        }
        for s in &profile.skills {
            let s = skill_with_required_frontmatter(s);
            if let Some(w) = skill_name_mismatch(&s) {
                work.warn(id, w);
            }
            write_skill(work, &p.skills.join(&s.name), &s, opts, id)?;
        }
        for a in &profile.agents {
            if kind.cli_agents {
                let path = p.agents.join(format!("{}.json", a.name));
                let mut def = Map::new();
                def.insert("name".into(), json!(a.name));
                if let Some(d) = &a.description {
                    def.insert("description".into(), json!(d));
                }
                def.insert("prompt".into(), json!(a.body.trim()));
                for (k, v) in &a.extra {
                    if k != "name" {
                        def.insert(k.clone(), v.clone());
                    }
                }
                let text = serde_json::to_string_pretty(&Value::Object(def)).unwrap();
                write_agent(
                    work,
                    &path,
                    format!("{text}\n").as_bytes(),
                    opts,
                    id,
                    &a.name,
                )?;
            } else {
                let (text, dropped) =
                    documented_agent(a, AgentName::Required, &["model", "tools"], |_, _| true);
                note_agent_keys(work, id, kind.name, a, &dropped);
                let path = p.agents.join(format!("{}.md", a.name));
                write_agent(work, &path, text.as_bytes(), opts, id, &a.name)?;
            }
        }
        if profile.settings.contains_key(id) {
            work.info(
                id,
                format!(
                    "kitbag doesn't manage {} settings; settings.{id} was not applied",
                    kind.name
                ),
            );
        }
        Ok(())
    }
}

/// Capture the CLI's JSON agent configs in `dir`.
fn capture_cli_agents(cap: &mut Captured, dir: &Path, id: &str) -> Result<()> {
    for rel in crate::plan_fs::walk_files(dir, 500)? {
        if !rel.ends_with(".json") {
            continue;
        }
        let path = crate::plan_fs::join_rel(dir, &rel);
        let Some(text) = read_text_item(cap, &path, id) else {
            continue;
        };
        let stem = rel.strip_suffix(".json").unwrap_or(&rel);
        let name = stem.replace('/', "-");
        if !is_valid_name(&name) {
            cap.warn(
                id,
                format!("skipped {}: unsupported file name", path.display()),
            );
            continue;
        }
        let doc = match parse_value(Some(&text), &path) {
            Ok(d) => d,
            Err(e) => {
                cap.warn(id, format!("skipped {}: {e:#}", path.display()));
                continue;
            }
        };
        let Some(def) = doc.as_object() else {
            cap.warn(
                id,
                format!("skipped {}: expected a JSON object", path.display()),
            );
            continue;
        };
        let mut extra = Map::new();
        for (k, v) in def {
            if k != "name" && k != "description" && k != "prompt" {
                extra.insert(k.clone(), v.clone());
            }
        }
        let agent = Agent {
            name: def
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string(),
            description: str_of(def.get("description")),
            extra,
            body: str_of(def.get("prompt")).unwrap_or_default(),
            ..Default::default()
        };
        if add_agent(cap, agent, id) {
            cap.sources.push(path);
        }
    }
    Ok(())
}

impl Adapter for KiroCli {
    fn id(&self) -> &'static str {
        CLI.id
    }
    fn name(&self) -> &'static str {
        CLI.name
    }
    fn docs(&self) -> &'static str {
        CLI.docs
    }
    fn scopes(&self) -> &'static [Scope] {
        Kiro(CLI).scopes()
    }
    fn support(&self, scope: Scope) -> [(Feature, Support); 8] {
        Kiro(CLI).support(scope)
    }
    fn locations(&self, env: &Env) -> Vec<(&'static str, PathBuf)> {
        Kiro(CLI).locations(env)
    }
    fn detect(&self, env: &Env) -> bool {
        Kiro(CLI).detect(env)
    }
    fn capture(&self, env: &Env) -> Result<Captured> {
        Kiro(CLI).capture(env)
    }
    fn apply(
        &self,
        profile: &Profile,
        env: &Env,
        opts: &ApplyOptions,
        work: &mut Work,
    ) -> Result<()> {
        Kiro(CLI).apply(profile, env, opts, work)
    }
}

impl Adapter for KiroIde {
    fn id(&self) -> &'static str {
        IDE.id
    }
    fn name(&self) -> &'static str {
        IDE.name
    }
    fn docs(&self) -> &'static str {
        IDE.docs
    }
    fn scopes(&self) -> &'static [Scope] {
        Kiro(IDE).scopes()
    }
    fn support(&self, scope: Scope) -> [(Feature, Support); 8] {
        Kiro(IDE).support(scope)
    }
    fn locations(&self, env: &Env) -> Vec<(&'static str, PathBuf)> {
        Kiro(IDE).locations(env)
    }
    fn detect(&self, env: &Env) -> bool {
        Kiro(IDE).detect(env)
    }
    fn capture(&self, env: &Env) -> Result<Captured> {
        Kiro(IDE).capture(env)
    }
    fn apply(
        &self,
        profile: &Profile,
        env: &Env,
        opts: &ApplyOptions,
        work: &mut Work,
    ) -> Result<()> {
        Kiro(IDE).apply(profile, env, opts, work)
    }
}

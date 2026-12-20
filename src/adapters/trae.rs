//! Trae (ByteDance's AI IDE): MCP servers (project), instructions, rules,
//! commands, skills and subagents.
//!
//! * MCP, project: `mcpServers` in `.trae/mcp.json`, the standard shape.
//!   Trae documents no user-level MCP file (its servers are managed in the
//!   IDE settings UI), so nothing is written at user scope. Links nothing
//!   but `${workspaceFolder}` is expanded by Trae, so `${VAR}` references
//!   are resolved at apply time (or kept with `--secrets never`).
//! * Instructions: a managed block in `kitbag-instructions.md` in the rules
//!   folder (`.trae/rules/` in a project, `~/.trae/user_rules/` at user
//!   scope); a file of its own, so the other rule files there are untouched.
//! * Rules: `.trae/rules/*.md` and `~/.trae/user_rules/*.md` with Trae's
//!   `description`/`globs` (one comma-separated value)/`alwaysApply`
//!   frontmatter.
//! * Commands: `.trae/commands/*.md` and `~/.trae/commands/*.md` with
//!   `name`/`description` frontmatter.
//! * Skills: `.trae/skills/<name>/SKILL.md` and `~/.trae/skills/<name>/SKILL.md`.
//! * Agents: `.trae/agents/*.md`, project scope only (Trae documents a user
//!   directory only for its CN build).
//!
//! Docs: <https://docs.trae.ai/ide/rules?_lang=en>,
//! <https://docs.trae.ai/ide/add-mcp-servers?_lang=en>

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    AgentName, Resolver, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    server_entries, server_from_json, servers_for, skill_name_mismatch,
    skill_with_required_frontmatter, write_agent, write_command, write_instructions, write_rule,
    write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::frontmatter;
use crate::model::{Profile, Rule, RuleMode, Transport};
use crate::profile_io::{command_from_markdown, rule_from_markdown};

const ID: &str = "trae";
const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const AGENT_KEYS: &[&str] = &["model", "tools", "disallowedTools"];
const INSTRUCTIONS_FILE: &str = "kitbag-instructions.md";

pub struct Trae;

fn trae_dir(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".trae"),
        Scope::Project => env.project.join(".trae"),
    }
}

fn rules_dir(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => trae_dir(env).join("user_rules"),
        Scope::Project => trae_dir(env).join("rules"),
    }
}

struct Paths {
    mcp: PathBuf,
    instructions: PathBuf,
    rules: PathBuf,
    commands: PathBuf,
    skills: PathBuf,
    agents: PathBuf,
}

fn paths(env: &Env) -> Paths {
    let b = trae_dir(env);
    Paths {
        mcp: b.join("mcp.json"),
        instructions: rules_dir(env).join(INSTRUCTIONS_FILE),
        rules: rules_dir(env),
        commands: b.join("commands"),
        skills: b.join("skills"),
        agents: b.join("agents"),
    }
}

/// A profile rule as a Trae rule file.
fn trae_rule(r: &Rule) -> String {
    let always = match r.mode() {
        RuleMode::Always => Some(true),
        RuleMode::OnDemand => Some(false),
        RuleMode::Globs => None,
    };
    let globs = if r.globs.is_empty() {
        Value::Null
    } else {
        json!(r.globs.join(","))
    };
    frontmatter::render(
        &[
            ("description", frontmatter::opt(&r.description)),
            ("globs", globs),
            ("alwaysApply", always.map_or(Value::Null, Value::Bool)),
        ],
        &r.body,
    )
}

/// A profile command as a Trae command file.
fn trae_command(c: &crate::model::Command) -> String {
    let mut entries: Vec<(&str, Value)> = vec![
        ("name", json!(c.name)),
        ("description", frontmatter::opt(&c.description)),
        ("argument-hint", frontmatter::opt(&c.argument_hint)),
    ];
    entries.extend(c.extra.iter().map(|(k, v)| (k.as_str(), v.clone())));
    frontmatter::render(&entries, &c.body)
}

impl Adapter for Trae {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Trae"
    }
    fn docs(&self) -> &'static str {
        "https://docs.trae.ai/ide/add-mcp-servers?_lang=en"
    }
    fn scopes(&self) -> &'static [Scope] {
        &[Scope::User, Scope::Project]
    }
    fn support(&self, scope: Scope) -> [(Feature, Support); 8] {
        Feature::ALL.map(|f| {
            let s = match f {
                Feature::Instructions | Feature::Rules | Feature::Commands | Feature::Skills => {
                    Support::Native
                }
                Feature::Mcp | Feature::Agents if scope == Scope::Project => Support::Native,
                _ => Support::None,
            };
            (f, s)
        })
    }

    fn locations(&self, env: &Env) -> Vec<(&'static str, PathBuf)> {
        let p = paths(env);
        let mut out = vec![
            ("instructions", p.instructions.clone()),
            ("rules", p.rules.clone()),
            ("commands", p.commands),
            ("skills", p.skills),
        ];
        if env.scope == Scope::Project {
            out.insert(0, ("mcp", p.mcp));
            out.push(("agents", p.agents));
        }
        out
    }

    fn detect(&self, env: &Env) -> bool {
        trae_dir(env).is_dir()
    }

    fn capture(&self, env: &Env) -> Result<Captured> {
        let mut cap = Captured::for_env(env);
        let p = paths(env);
        if env.scope == Scope::Project
            && let Some(text) = cap.read_config(&p.mcp, ID)?
        {
            cap.sources.push(p.mcp.clone());
            let doc = parse_value(Some(&text), &p.mcp)?;
            for (name, def) in
                server_entries(&mut cap, ID, &p.mcp, "mcpServers", doc.get("mcpServers"))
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
                if cap.profile.rules.iter().any(|r| r.name == name) {
                    return;
                }
                cap.rule_files.push((name.to_string(), path.to_path_buf()));
                add_rule(cap, rule_from_markdown(name, text), ID);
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
        if env.scope == Scope::Project {
            capture_agent_dir(&mut cap, &p.agents, None, ID, "an agent")?;
        }
        capture_instructions(&mut cap, &p.instructions, ID)?;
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
        if env.scope == Scope::Project {
            let mut servers = Vec::new();
            for (name, s) in servers_for(profile, ID, work, false) {
                let mut res = Resolver::new(env, opts);
                let mut def = Map::new();
                if s.transport() == Transport::Stdio {
                    def.insert(
                        "command".into(),
                        json!(res.value(s.command.as_deref().unwrap_or_default(), "command", work)),
                    );
                    if !s.args.is_empty() {
                        let args: Vec<String> = s
                            .args
                            .iter()
                            .enumerate()
                            .map(|(i, a)| res.value(a, &format!("args[{i}]"), work))
                            .collect();
                        def.insert("args".into(), json!(args));
                    }
                    if !s.env.is_empty() {
                        let e: Map<String, Value> = s
                            .env
                            .iter()
                            .map(|(k, v)| {
                                (k.clone(), json!(res.value(v, &format!("env.{k}"), work)))
                            })
                            .collect();
                        def.insert("env".into(), Value::Object(e));
                    }
                    if let Some(cwd) = &s.cwd {
                        def.insert("cwd".into(), json!(res.value(cwd, "cwd", work)));
                    }
                } else {
                    def.insert(
                        "url".into(),
                        json!(res.value(s.url.as_deref().unwrap_or_default(), "url", work)),
                    );
                    let kind = if s.transport() == Transport::Sse {
                        "sse"
                    } else {
                        "streamable-http"
                    };
                    def.insert("type".into(), json!(kind));
                    if !s.headers.is_empty() {
                        let h: Map<String, Value> = s
                            .headers
                            .iter()
                            .map(|(k, v)| {
                                (
                                    k.clone(),
                                    json!(res.value(v, &format!("headers.{k}"), work)),
                                )
                            })
                            .collect();
                        def.insert("headers".into(), Value::Object(h));
                    }
                    if s.cwd.is_some() {
                        work.warn(ID, format!("MCP server '{name}': 'cwd' only applies to local servers and was dropped"));
                    }
                }
                res.finish(work, ID, "Trae", name, "mcp.json");
                servers.push((name.clone(), Value::Object(def)));
            }
            merge_json_servers(
                work,
                &p.mcp,
                &["mcpServers"],
                &servers,
                MANAGED_KEYS,
                opts,
                ID,
            )?;
        } else if !profile.mcp_servers.is_empty() {
            work.info(
                ID,
                "Trae documents no user-level MCP file, so its MCP servers are written only in a project's .trae/mcp.json (apply with --project)",
            );
        }

        let without_rules;
        let instr_profile = {
            without_rules = Profile {
                rules: Vec::new(),
                ..profile.clone()
            };
            &without_rules
        };
        write_instructions(work, &p.instructions, instr_profile, opts, false, ID)?;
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
            let path = p.rules.join(&file);
            write_rule(work, &path, trae_rule(r).as_bytes(), opts, ID, &r.name)?;
        }
        for c in &profile.commands {
            let path = p.commands.join(format!("{}.md", c.name));
            write_command(work, &path, trae_command(c).as_bytes(), opts, ID, &c.name)?;
        }
        for s in &profile.skills {
            let s = skill_with_required_frontmatter(s);
            if let Some(w) = skill_name_mismatch(&s) {
                work.warn(ID, w);
            }
            write_skill(work, &p.skills.join(&s.name), &s, opts, ID)?;
        }
        if env.scope == Scope::Project {
            for a in &profile.agents {
                let (text, dropped) =
                    documented_agent(a, AgentName::Required, AGENT_KEYS, |_, _| true);
                note_agent_keys(work, ID, "Trae", a, &dropped);
                let path = p.agents.join(format!("{}.md", a.name));
                write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
            }
        } else if !profile.agents.is_empty() {
            work.info(
                ID,
                "Trae's subagents are project files (.trae/agents/), so the profile's agents are written only with --project",
            );
        }
        if profile.settings.contains_key(ID) {
            work.info(
                ID,
                "kitbag doesn't manage Trae settings; settings.trae was not applied",
            );
        }
        Ok(())
    }
}

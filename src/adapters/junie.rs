//! JetBrains Junie: MCP servers, instructions (folded rules), commands,
//! skills and agents.
//!
//! * MCP: `mcpServers` in `.junie/mcp/mcp.json` (project) and
//!   `~/.junie/mcp/mcp.json` (user), the JetBrains AI Assistant shape.
//!   Junie's docs describe no env-reference expansion for it, so references
//!   are resolved at apply time (or kept with `--secrets never`).
//! * Instructions: `.junie/AGENTS.md` (project) and `~/.junie/AGENTS.md`
//!   (user), plain markdown. Junie loads that file exclusively when it is
//!   present, so profile rules are folded into it as labelled sections.
//!   Capture also reads `.junie/playbook.md` and `.junie/rules/*.md` when
//!   there is no `.junie/AGENTS.md` (the layout Junie uses then), and the
//!   legacy `.junie/guidelines.md`.
//! * Commands: `.junie/commands/*.md` and `~/.junie/commands/*.md`.
//! * Skills: `.junie/skills/<name>/SKILL.md` and `~/.junie/skills/<name>/SKILL.md`.
//! * Agents: `.junie/agents/*.md` and `~/.junie/agents/*.md`.
//!
//! Docs: <https://junie.jetbrains.com/docs/guidelines-and-memory.html>,
//! <https://junie.jetbrains.com/docs/custom-slash-commands.html>

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    AgentName, Resolver, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    server_entries, server_from_json, servers_for, skill_name_mismatch,
    skill_with_required_frontmatter, write_agent, write_command, write_instructions, write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::model::{Profile, Transport};
use crate::profile_io::{command_from_markdown, command_to_markdown, rule_from_markdown};

const ID: &str = "junie";
const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const AGENT_KEYS: &[&str] = &["model", "tools"];

pub struct Junie;

fn base(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".junie"),
        Scope::Project => env.project.join(".junie"),
    }
}

struct Paths {
    mcp: PathBuf,
    instructions: PathBuf,
    rules: PathBuf,
    playbook: PathBuf,
    legacy: PathBuf,
    commands: PathBuf,
    skills: PathBuf,
    agents: PathBuf,
}

fn paths(env: &Env) -> Paths {
    let b = base(env);
    Paths {
        mcp: b.join("mcp").join("mcp.json"),
        instructions: b.join("AGENTS.md"),
        rules: b.join("rules"),
        playbook: b.join("playbook.md"),
        legacy: b.join("guidelines.md"),
        commands: b.join("commands"),
        skills: b.join("skills"),
        agents: b.join("agents"),
    }
}

impl Adapter for Junie {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "JetBrains Junie"
    }
    fn docs(&self) -> &'static str {
        "https://junie.jetbrains.com/docs/guidelines-and-memory.html"
    }
    fn scopes(&self) -> &'static [Scope] {
        &[Scope::User, Scope::Project]
    }
    fn support(&self, _scope: Scope) -> [(Feature, Support); 8] {
        Feature::ALL.map(|f| {
            let s = match f {
                Feature::Mcp | Feature::Instructions => Support::Native,
                Feature::Rules => Support::Folded,
                Feature::Commands | Feature::Skills | Feature::Agents => Support::Native,
                _ => Support::None,
            };
            (f, s)
        })
    }

    fn locations(&self, env: &Env) -> Vec<(&'static str, PathBuf)> {
        let p = paths(env);
        vec![
            ("mcp", p.mcp),
            ("instructions", p.instructions.clone()),
            ("rules", p.instructions),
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
        if let Some(text) = cap.read_config(&p.mcp, ID)? {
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
        if p.instructions.is_file() {
            capture_instructions(&mut cap, &p.instructions, ID)?;
        } else {
            if p.playbook.is_file() {
                capture_instructions(&mut cap, &p.playbook, ID)?;
            }
            capture_md_files(
                &mut cap,
                &p.rules,
                ".md",
                false,
                None,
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
            if !p.instructions.is_file() && p.legacy.is_file() && cap.profile.instructions.is_none()
            {
                capture_instructions(&mut cap, &p.legacy, ID)?;
            }
        }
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
                        .map(|(k, v)| (k.clone(), json!(res.value(v, &format!("env.{k}"), work))))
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
            res.finish(work, ID, "Junie", name, "mcp.json");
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

        write_instructions(work, &p.instructions, profile, opts, true, ID)?;
        if !profile.rules.is_empty() {
            work.info(ID, "Junie loads one guidelines file, so the profile's rules are folded into .junie/AGENTS.md as labelled sections");
        }
        // The legacy multi-file layout (playbook.md, rules/) is left alone.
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
            note_agent_keys(work, ID, "Junie", a, &dropped);
            let path = p.agents.join(format!("{}.md", a.name));
            write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
        }
        if profile.settings.contains_key(ID) {
            work.info(
                ID,
                "kitbag doesn't manage Junie settings; settings.junie was not applied",
            );
        }
        Ok(())
    }
}

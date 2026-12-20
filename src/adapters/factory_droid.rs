//! Factory Droid: MCP servers, instructions, rules, commands, skills
//! and custom droids (agents).
//!
//! * MCP: `mcpServers` in `.factory/mcp.json` (project) and
//!   `~/.factory/mcp.json` (user), the standard shape. Factory expands
//!   `${VAR}` in its MCP config, so references are written `${VAR}` and
//!   defaults resolved now. Per-server `oauth` is not carried (Factory's
//!   shape differs from the canonical one).
//! * Instructions: `AGENTS.md` in a project (shared with Codex, Cursor and
//!   others) and `~/.factory/AGENTS.md` at user scope. At user scope there
//!   is no rules folder documented, so rules are folded into that file.
//! * Rules: `.factory/rules/*.md` in a project, plain markdown with a first
//!   line saying when it applies if it is not always on.
//! * Commands: `.factory/commands/*.md` and `~/.factory/commands/*.md`
//!   with `description`/`argument-hint` frontmatter.
//! * Skills: `.factory/skills/<name>/SKILL.md` and `~/.factory/skills/<name>/SKILL.md`.
//! * Agents (droids): `.factory/droids/*.md` and `~/.factory/droids/*.md`.
//!
//! Docs: <https://docs.factory.com/harness/mcp>,
//! <https://docs.factory.com/harness/agents-md>

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    AgentName, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    render_server, rule_from_lead_line, rule_lead_line, server_entries, server_from_json,
    servers_for, skill_name_mismatch, skill_with_required_frontmatter, write_agent, write_command,
    write_instructions, write_rule, write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::model::{Profile, Transport};
use crate::profile_io::{command_from_markdown, command_to_markdown};
use crate::secrets::RefStyle;

const ID: &str = "factory-droid";
const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const AGENT_KEYS: &[&str] = &["model", "reasoningEffort", "tools"];

pub struct FactoryDroid;

fn base(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".factory"),
        Scope::Project => env.project.join(".factory"),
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
    let b = base(env);
    Paths {
        mcp: b.join("mcp.json"),
        instructions: match env.scope {
            Scope::User => b.join("AGENTS.md"),
            Scope::Project => env.project.join("AGENTS.md"),
        },
        rules: b.join("rules"),
        commands: b.join("commands"),
        skills: b.join("skills"),
        agents: b.join("droids"),
    }
}

impl Adapter for FactoryDroid {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Factory Droid"
    }
    fn docs(&self) -> &'static str {
        "https://docs.factory.com/harness/mcp"
    }
    fn scopes(&self) -> &'static [Scope] {
        &[Scope::User, Scope::Project]
    }
    fn support(&self, scope: Scope) -> [(Feature, Support); 8] {
        Feature::ALL.map(|f| {
            let s = match f {
                Feature::Mcp | Feature::Instructions => Support::Native,
                Feature::Rules if scope == Scope::Project => Support::Native,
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
            if env.scope == Scope::Project {
                ("rules", p.rules.clone())
            } else {
                ("rules", p.instructions.clone())
            },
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
                if def.contains_key("oauth") {
                    cap.info(
                        ID,
                        format!("MCP server '{name}': its Factory oauth settings were not captured (kitbag does not carry this tool's oauth shape)"),
                    );
                }
                import_server(&mut cap, ID, name, s, false);
            }
        }
        if env.scope == Scope::Project {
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
                    add_rule(cap, rule_from_lead_line(name, text), ID);
                },
            )?;
            capture_instructions(&mut cap, &p.instructions, ID)?;
        } else {
            capture_instructions(&mut cap, &p.instructions, ID)?;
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
        capture_agent_dir(&mut cap, &p.agents, None, ID, "a droid")?;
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
            if s.oauth.is_some() {
                work.warn(
                    ID,
                    format!("MCP server '{name}': its OAuth settings were not written; Factory's oauth shape is not carried by kitbag, sign in again in Factory Droid"),
                );
            }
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
            &p.mcp,
            &["mcpServers"],
            &servers,
            MANAGED_KEYS,
            opts,
            ID,
        )?;

        let user = env.scope == Scope::User;
        write_instructions(work, &p.instructions, profile, opts, user, ID)?;
        if user && !profile.rules.is_empty() {
            work.info(ID, "Factory Droid documents no user rules folder, so the profile's rules are folded into ~/.factory/AGENTS.md");
        }
        if env.scope == Scope::Project {
            for r in &profile.rules {
                let path = p.rules.join(format!("{}.md", r.name));
                let body = r.body.trim();
                let text = match rule_lead_line(r) {
                    Some(lead) => format!("{lead}\n\n{body}\n"),
                    None => format!("{body}\n"),
                };
                write_rule(work, &path, text.as_bytes(), opts, ID, &r.name)?;
            }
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
            let (text, dropped) = documented_agent(a, AgentName::Required, AGENT_KEYS, |_, _| true);
            note_agent_keys(work, ID, "Factory Droid", a, &dropped);
            let path = p.agents.join(format!("{}.md", a.name));
            write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
        }
        if profile.settings.contains_key(ID) {
            work.info(ID, "kitbag doesn't manage Factory Droid settings; settings.factory-droid was not applied");
        }
        Ok(())
    }
}

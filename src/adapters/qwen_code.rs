//! Qwen Code: MCP servers, instructions, rules, commands, skills and agents.
//!
//! Qwen Code is a Gemini CLI / Claude Code lineage fork, and reads much the
//! same shapes as Gemini CLI.
//!
//! * MCP: `mcpServers` in `settings.json` (`~/.qwen/settings.json` at user
//!   scope, `.qwen/settings.json` in a project), the Claude shape with
//!   `command`/`args`/`env`/`cwd` for local servers and `url`/`headers`
//!   for remote ones. At project scope a root `.mcp.json` is also read on
//!   capture (never written). Qwen Code expands `${VAR}` in settings, so
//!   references are written `${VAR}` and defaults are resolved now.
//!   `includeTools`/`excludeTools` tool filters are carried through the
//!   common tool-filter machinery only where kitbag has a dialect for this
//!   target, which it does not, so they are noted and dropped.
//! * Instructions: `QWEN.md` in a project and `~/.qwen/QWEN.md` at user scope.
//! * Rules: `.qwen/rules/*.md` and `~/.qwen/rules/*.md`, with `paths`
//!   (the rule's globs) and `description` frontmatter. A rule without globs
//!   is written without `paths` (always on).
//! * Commands: `.qwen/commands/*.md` and `~/.qwen/commands/*.md`, markdown
//!   with `description`/`argument-hint` frontmatter.
//! * Skills: `.qwen/skills/<name>/SKILL.md` and `~/.qwen/skills/<name>/SKILL.md`.
//! * Agents: `.qwen/agents/*.md` and `~/.qwen/agents/*.md`.
//! * Output styles are not carried.
//!
//! Docs: <https://github.com/QwenLM/qwen-code/blob/main/docs/users/features/mcp.md>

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

const ID: &str = "qwen-code";
const MANAGED_KEYS: &[&str] = &["command", "args", "env", "cwd", "url", "headers", "type"];
const AGENT_KEYS: &[&str] = &["model", "tools", "color"];

pub struct QwenCode;

fn base(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".qwen"),
        Scope::Project => env.project.join(".qwen"),
    }
}

struct Paths {
    settings: PathBuf,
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
        instructions: match env.scope {
            Scope::User => b.join("QWEN.md"),
            Scope::Project => env.project.join("QWEN.md"),
        },
        rules: b.join("rules"),
        commands: b.join("commands"),
        skills: b.join("skills"),
        agents: b.join("agents"),
    }
}

/// A profile rule as a Qwen Code rule file.
fn qwen_rule(r: &Rule) -> String {
    frontmatter::render(
        &[
            ("description", frontmatter::opt(&r.description)),
            ("paths", json!(r.globs)),
        ],
        &r.body,
    )
}

impl Adapter for QwenCode {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Qwen Code"
    }
    fn docs(&self) -> &'static str {
        "https://github.com/QwenLM/qwen-code/blob/main/docs/users/features/mcp.md"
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
            ("mcp", p.settings.clone()),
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
        if env.scope == Scope::Project {
            files.push(env.project.join(".mcp.json"));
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
                s.oauth = crate::oauth::read(ID, def);
                import_server(&mut cap, ID, name, s, false);
            }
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
            if s.cwd.is_some() && s.transport() != Transport::Stdio {
                work.warn(
                    ID,
                    format!(
                        "MCP server '{name}': 'cwd' only applies to local servers and was dropped"
                    ),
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
            }
            super::common::add_oauth(work, ID, name, (s, &rendered), &mut def);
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
            if r.mode() == RuleMode::OnDemand {
                work.info(
                    ID,
                    format!("rule '{}' is on-demand in the profile; Qwen Code rule files have no on-demand mode, so it is written without `paths` and always loads", r.name),
                );
            }
            let path = p.rules.join(format!("{}.md", r.name));
            let rule = if r.mode() == RuleMode::OnDemand {
                Rule {
                    globs: Vec::new(),
                    ..r.clone()
                }
            } else {
                r.clone()
            };
            write_rule(work, &path, qwen_rule(&rule).as_bytes(), opts, ID, &r.name)?;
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
            note_agent_keys(work, ID, "Qwen Code", a, &dropped);
            let path = p.agents.join(format!("{}.md", a.name));
            write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
        }
        if profile.settings.contains_key(ID) {
            work.info(
                ID,
                "kitbag doesn't manage Qwen Code settings; settings.qwen-code was not applied",
            );
        }
        Ok(())
    }
}

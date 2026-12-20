//! Kilo Code: MCP servers, instructions, rules, commands, skills and agents.
//!
//! * MCP: the `mcp` object of `kilo.jsonc` (or `kilo.json`): in a project at
//!   the root or under `.kilo/`, and at user scope in `~/.config/kilo/`.
//!   A local server is `{type: "local", command: [<cmd>, <args>...],
//!   environment, cwd, enabled}`; a remote one `{type: "remote", url,
//!   headers, enabled}`. Kilo expands `{env:VAR}` only in the trusted global
//!   config, so at user scope references are written that way and at project
//!   scope they stay `${VAR}` (Kilo passes them through literally, with a
//!   warning): a project config carrying `{env:` would be dropped whole.
//!   `enabled: false` switches a server off.
//! * Instructions: `AGENTS.md` in a project (shared with Codex, Cursor and
//!   others) and `~/.config/kilo/AGENTS.md` at user scope.
//! * Rules: `.kilo/rules/*.md` in a project and `~/.kilo/rules/*.md` at user
//!   scope (the global rules folder is not under `~/.config/kilo/`). Kilo has
//!   no documented file-scoped rules there, so a scoped rule gets a first
//!   line saying which files it is for.
//! * Commands: `.kilo/commands/*.md` and `~/.config/kilo/commands/*.md`.
//! * Skills: `.kilo/skills/<name>/SKILL.md` and `~/.kilo/skills/<name>/SKILL.md`.
//! * Agents: `.kilo/agents/*.md` and `~/.config/kilo/agents/*.md`.
//!
//! Docs: <https://kilo.ai/docs/automate/mcp/using-in-kilo-code>,
//! <https://kilo.ai/docs/automate/extending/plugins>

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    add_command, add_rule, capture_agent_dir, capture_instructions, capture_md_files,
    capture_skills_dir, documented_agent, import_server, merge_json_servers, note_agent_keys,
    render_server, rule_from_lead_line, rule_lead_line, server_entries, servers_for,
    skill_name_mismatch, skill_with_required_frontmatter, string_list, write_agent, write_command,
    write_instructions, write_rule, write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::model::{Profile, Transport};
use crate::profile_io::{command_from_markdown, command_to_markdown};
use crate::secrets::{RefStyle, has_ref, normalize_brace_refs};

const ID: &str = "kilo";
/// Server keys kitbag writes under `mcp`.
const MANAGED_KEYS: &[&str] = &[
    "type",
    "command",
    "environment",
    "cwd",
    "url",
    "headers",
    "enabled",
    "oauth",
];
/// Agent frontmatter keys Kilo's agent files document.
const AGENT_KEYS: &[&str] = &["model", "tools", "description"];

pub struct Kilo;

fn global_dir(env: &Env) -> PathBuf {
    env.home.join(".config").join("kilo")
}

/// The existing kilo config file of a directory (`kilo.json`, else
/// `kilo.jsonc`), or `create` when neither is there.
fn config_in(dir: &Path, create: &str) -> PathBuf {
    let json = dir.join("kilo.json");
    if json.is_file() {
        return json;
    }
    let jsonc = dir.join("kilo.jsonc");
    if jsonc.is_file() {
        return jsonc;
    }
    dir.join(create)
}

pub fn mcp_file(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => config_in(&global_dir(env), "kilo.jsonc"),
        Scope::Project => {
            let root = config_in(&env.project, "kilo.jsonc");
            if root.is_file() || !config_in(&env.project.join(".kilo"), "kilo.jsonc").is_file() {
                root
            } else {
                config_in(&env.project.join(".kilo"), "kilo.jsonc")
            }
        }
    }
}

fn instructions_file(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => global_dir(env).join("AGENTS.md"),
        Scope::Project => env.project.join("AGENTS.md"),
    }
}

fn kilo_dir(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".kilo"),
        Scope::Project => env.project.join(".kilo"),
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
    Paths {
        mcp: mcp_file(env),
        instructions: instructions_file(env),
        rules: kilo_dir(env).join("rules"),
        commands: match env.scope {
            Scope::User => global_dir(env).join("commands"),
            Scope::Project => env.project.join(".kilo").join("commands"),
        },
        skills: kilo_dir(env).join("skills"),
        agents: match env.scope {
            Scope::User => global_dir(env).join("agents"),
            Scope::Project => env.project.join(".kilo").join("agents"),
        },
    }
}

impl Adapter for Kilo {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Kilo Code"
    }
    fn docs(&self) -> &'static str {
        "https://kilo.ai/docs/automate/mcp/using-in-kilo-code"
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
            ("mcp", p.mcp),
            ("instructions", p.instructions),
            ("rules", p.rules),
            ("commands", p.commands),
            ("skills", p.skills),
            ("agents", p.agents),
        ]
    }

    fn detect(&self, env: &Env) -> bool {
        match env.scope {
            Scope::User => global_dir(env).is_dir() || env.home.join(".kilo").is_dir(),
            Scope::Project => {
                env.project.join(".kilo").is_dir()
                    || env.project.join("kilo.json").is_file()
                    || env.project.join("kilo.jsonc").is_file()
            }
        }
    }

    fn capture(&self, env: &Env) -> Result<Captured> {
        let mut cap = Captured::for_env(env);
        let p = paths(env);
        let mut files = vec![p.mcp.clone()];
        if env.scope == Scope::Project {
            let alt = config_in(&env.project.join(".kilo"), "kilo.jsonc");
            if alt != p.mcp && alt.is_file() {
                files.push(alt);
            }
        }
        for file in &files {
            let Some(text) = cap.read_config(file, ID)? else {
                continue;
            };
            cap.sources.push(file.clone());
            let doc = parse_value(Some(&text), file)?;
            for (name, def) in server_entries(&mut cap, ID, file, "mcp", doc.get("mcp")) {
                let mut s = crate::model::McpServer::default();
                match def.get("type").and_then(Value::as_str) {
                    Some("local") => {
                        let cmd = string_list(def.get("command"));
                        if cmd.is_empty()
                            && let Some(c) = def.get("command").and_then(Value::as_str)
                        {
                            s.command = Some(c.to_string());
                            s.args = string_list(def.get("args"));
                        } else if let Some((c, rest)) = cmd.split_first() {
                            s.command = Some(c.clone());
                            s.args = rest.to_vec();
                        }
                        s.env = def
                            .get("environment")
                            .map(|v| super::common::string_map(Some(v)))
                            .unwrap_or_default();
                        s.cwd = def.get("cwd").and_then(Value::as_str).map(str::to_string);
                    }
                    Some("remote") => {
                        s.url = def.get("url").and_then(Value::as_str).map(str::to_string);
                        s.headers = super::common::string_map(def.get("headers"));
                    }
                    Some("toggle") | None
                        if !def.contains_key("command") && !def.contains_key("url") =>
                    {
                        cap.info(
                            ID,
                            format!(
                                "MCP server '{name}' in {} is a bare toggle with no command or url of its own and was not captured",
                                file.display()
                            ),
                        );
                        continue;
                    }
                    Some(other) => {
                        cap.warn(
                            ID,
                            format!("skipped MCP server '{name}': unknown type '{other}' (Kilo's docs list local and remote)"),
                        );
                        continue;
                    }
                    None => {
                        // No type: read a url server as remote and a command
                        // server as local, as the fields say.
                        s.url = def.get("url").and_then(Value::as_str).map(str::to_string);
                        s.headers = super::common::string_map(def.get("headers"));
                        s.env = def
                            .get("environment")
                            .map(|v| super::common::string_map(Some(v)))
                            .unwrap_or_default();
                        if s.command.is_none()
                            && let Some(cmd) = def.get("command").and_then(Value::as_str)
                        {
                            s.command = Some(cmd.to_string());
                            s.args = string_list(def.get("args"));
                        }
                    }
                }
                s.disabled = def.get("enabled") == Some(&Value::Bool(false));
                s.transport = match def.get("type").and_then(Value::as_str) {
                    Some("remote") => Some(Transport::Http),
                    _ => None,
                };
                let s = s.map_strings(normalize_brace_refs);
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
                add_rule(cap, rule_from_lead_line(name, text), ID);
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
                add_command(cap, command_from_markdown(name, text), ID);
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
        let style = if env.scope == Scope::User {
            RefStyle::EnvBrace
        } else {
            RefStyle::Dollar
        };
        let mut servers = Vec::new();
        for (name, s) in servers_for(profile, ID, work, true) {
            if env.scope == Scope::Project && s.strings().iter().any(|(_, v)| has_ref(v)) {
                work.warn(
                    ID,
                    format!(
                        "MCP server '{name}': Kilo does not expand env references in a project config, so ${{VAR}} references there are written literally (use user scope for {{env:VAR}} expansion)"
                    ),
                );
            }
            if s.oauth.is_some() {
                work.warn(
                    ID,
                    format!("MCP server '{name}': its OAuth settings were not written; Kilo's oauth shape is not carried by kitbag, sign in again in Kilo"),
                );
            }
            let s = render_server(s, style, env, work);
            let mut def = Map::new();
            if s.transport() == Transport::Stdio {
                def.insert("type".into(), json!("local"));
                let mut command = vec![s.command.clone().unwrap_or_default()];
                command.extend(s.args.iter().cloned());
                def.insert("command".into(), json!(command));
                if !s.env.is_empty() {
                    def.insert("environment".into(), json!(s.env));
                }
                if let Some(cwd) = &s.cwd {
                    def.insert("cwd".into(), json!(cwd));
                }
            } else {
                def.insert("type".into(), json!("remote"));
                def.insert("url".into(), json!(s.url));
                if !s.headers.is_empty() {
                    def.insert("headers".into(), json!(s.headers));
                }
                if s.cwd.is_some() {
                    work.warn(ID, format!("MCP server '{name}': 'cwd' only applies to local servers and was dropped"));
                }
            }
            def.insert("enabled".into(), json!(!s.disabled));
            servers.push((name.clone(), Value::Object(def)));
        }
        merge_json_servers(work, &p.mcp, &["mcp"], &servers, MANAGED_KEYS, opts, ID)?;

        let user = env.scope == Scope::User;
        let without_rules;
        let (instr_profile, fold) = if user {
            without_rules = Profile {
                rules: Vec::new(),
                ..profile.clone()
            };
            (&without_rules, true)
        } else {
            (profile, false)
        };
        write_instructions(work, &p.instructions, instr_profile, opts, fold, ID)?;
        for r in &profile.rules {
            let path = p.rules.join(format!("{}.md", r.name));
            let body = r.body.trim();
            let text = match rule_lead_line(r) {
                Some(lead) => format!("{lead}\n\n{body}\n"),
                None => format!("{body}\n"),
            };
            write_rule(work, &path, text.as_bytes(), opts, ID, &r.name)?;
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
            let (text, dropped) =
                documented_agent(a, super::common::AgentName::Optional, AGENT_KEYS, |_, _| {
                    true
                });
            note_agent_keys(work, ID, "Kilo Code", a, &dropped);
            let path = p.agents.join(format!("{}.md", a.name));
            write_agent(work, &path, text.as_bytes(), opts, ID, &a.name)?;
        }
        note_settings(profile, work);
        Ok(())
    }
}

pub(super) fn note_settings(profile: &Profile, work: &mut Work) {
    if profile.settings.contains_key(ID) {
        work.info(
            ID,
            "kitbag doesn't manage this tool's settings; they were not applied",
        );
    }
}

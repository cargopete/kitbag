//! Warp: MCP servers, instructions (folded rules) and skills; commands
//! are written as skills, which is Warp's slash-command surface.
//!
//! * MCP: `mcpServers` in `.warp/.mcp.json` (project) and
//!   `~/.warp/.mcp.json` (user). Warp spells a local server's working
//!   directory `working_directory`, and expands `${VAR}` in its MCP
//!   config, so references are written `${VAR}` and defaults resolved now.
//! * Instructions: `AGENTS.md` in a project (shared with Codex, Cursor and
//!   others; Warp still reads a legacy `WARP.md` ahead of it, which kitbag
//!   leaves alone and warns about) and `~/.agents/AGENTS.md` at user scope.
//!   Warp has no rules folder, so profile rules are folded in.
//! * Skills: `.warp/skills/<name>/SKILL.md` and `~/.warp/skills/<name>/SKILL.md`.
//! * Commands: written as skills of the same name (Warp documents skills
//!   as its custom slash commands); no commands folder is written.
//! * Agents are not carried (Warp documents no custom subagents).
//!
//! Docs: <https://docs.warp.dev/agent-platform/capabilities/mcp/>,
//! <https://docs.warp.dev/agents/capabilities/rules/>

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Map, Value, json};

use super::common::{
    capture_instructions, capture_skills_dir, commands_as_skills, import_server,
    merge_json_servers, render_server, server_entries, server_from_json, servers_for,
    skill_with_required_frontmatter, write_instructions, write_skill,
};
use super::{Adapter, ApplyOptions, Captured, Env, Feature, Scope, Support, Work};
use crate::edit::json::parse_value;
use crate::model::{Profile, Transport};
use crate::secrets::RefStyle;

const ID: &str = "warp";
const MANAGED_KEYS: &[&str] = &[
    "command",
    "args",
    "env",
    "cwd",
    "working_directory",
    "url",
    "headers",
    "type",
];

pub struct Warp;

fn base(env: &Env) -> PathBuf {
    match env.scope {
        Scope::User => env.home.join(".warp"),
        Scope::Project => env.project.join(".warp"),
    }
}

struct Paths {
    mcp: PathBuf,
    instructions: PathBuf,
    skills: PathBuf,
}

fn paths(env: &Env) -> Paths {
    Paths {
        mcp: base(env).join(".mcp.json"),
        instructions: match env.scope {
            Scope::User => env.home.join(".agents").join("AGENTS.md"),
            Scope::Project => env.project.join("AGENTS.md"),
        },
        skills: base(env).join("skills"),
    }
}

impl Adapter for Warp {
    fn id(&self) -> &'static str {
        ID
    }
    fn name(&self) -> &'static str {
        "Warp"
    }
    fn docs(&self) -> &'static str {
        "https://docs.warp.dev/agent-platform/capabilities/mcp/"
    }
    fn scopes(&self) -> &'static [Scope] {
        &[Scope::User, Scope::Project]
    }
    fn support(&self, _scope: Scope) -> [(Feature, Support); 8] {
        Feature::ALL.map(|f| {
            let s = match f {
                Feature::Mcp | Feature::Instructions | Feature::Skills => Support::Native,
                Feature::Rules => Support::Folded,
                Feature::Commands => Support::Folded,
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
            ("skills", p.skills),
        ]
    }

    fn detect(&self, env: &Env) -> bool {
        match env.scope {
            Scope::User => env.home.join(".warp").is_dir(),
            Scope::Project => env.project.join(".warp").is_dir(),
        }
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
                if let Some(wd) = def.get("working_directory").and_then(Value::as_str) {
                    s.cwd = Some(wd.to_string());
                }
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
        capture_skills_dir(&mut cap, &p.skills, ID)?;
        capture_instructions(&mut cap, &p.instructions, ID)?;
        if env.scope == Scope::Project {
            let legacy = env.project.join("WARP.md");
            if legacy.is_file() && !p.instructions.is_file() {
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
                    def.insert("working_directory".into(), json!(cwd));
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

        write_instructions(work, &p.instructions, profile, opts, true, ID)?;
        if env.scope == Scope::Project && env.project.join("WARP.md").is_file() {
            work.warn(
                ID,
                "this project has a WARP.md, which Warp reads ahead of AGENTS.md, so the instructions kitbag writes to AGENTS.md may not be read by Warp; move WARP.md's content into AGENTS.md, or it will shadow it",
            );
        }
        if !profile.rules.is_empty() {
            work.info(ID, "Warp has no rules folder, so the profile's rules are folded into its instructions file");
        }
        let skills =
            commands_as_skills(work, ID, "Warp", &profile.skills, &profile.commands, false);
        if !profile.commands.is_empty() {
            work.info(
                ID,
                format!(
                    "Warp's slash commands are skills, so commands are written as skills in {}; no commands folder is written",
                    crate::ui::tildify(&p.skills, &work.home)
                ),
            );
        }
        for s in &skills {
            let s = skill_with_required_frontmatter(s);
            write_skill(work, &p.skills.join(&s.name), &s, opts, ID)?;
        }
        if profile.settings.contains_key(ID) {
            work.info(
                ID,
                "kitbag doesn't manage Warp settings; settings.warp was not applied",
            );
        }
        Ok(())
    }
}

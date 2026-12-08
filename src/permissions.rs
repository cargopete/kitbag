//! The portable `[permissions]` section: one allow / ask / deny list for tool
//! use and shell commands, in Claude Code's rule syntax (`Tool` or
//! `Tool(specifier)`, for example `Bash(npm test:*)` or `Read(./.env)`), and
//! each tool's own spelling of it.
//!
//! Tools with a documented permission format (checked 2026-12-08):
//!
//! * Claude Code: `permissions.allow` / `ask` / `deny` in `settings.json`
//!   (<https://code.claude.com/docs/en/permissions>), rules unchanged.
//! * Gemini CLI: `tools.allowed` and `tools.exclude` in `settings.json`, with
//!   `run_shell_command(prefix)` for shell commands
//!   (<https://geminicli.com/docs/reference/configuration/>). No `ask`.
//! * Codex: `prefix_rule(pattern = [...], decision = "allow" | "prompt" |
//!   "forbidden")` in `rules/*.rules` of the Codex home
//!   (<https://developers.openai.com/codex/rules>). Shell commands only.
//!
//! Every other target gets a warning in the plan, not a silent skip. Deny and
//! ask rules only restrict; allow rules skip a prompt, so a profile from a
//! remote source loses its `allow` list unless `--allow-risky-settings` is
//! given (see [`crate::policy::drop_risky_content`]). The MCP `tools_allow` /
//! `tools_deny` lists stay in [`crate::tool_filter`] and are written next to
//! these where a tool keeps both in one file.

use serde::{Deserialize, Serialize};

use crate::adapters::Scope;

/// What `[permissions]` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ask: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deny: Vec<String>,
}

impl Permissions {
    pub fn is_empty(&self) -> bool {
        self.allow.is_empty() && self.ask.is_empty() && self.deny.is_empty()
    }

    /// Add the rules of `other` that are not here yet.
    pub fn union(&mut self, other: &Permissions) {
        for (mine, theirs) in [
            (&mut self.allow, &other.allow),
            (&mut self.ask, &other.ask),
            (&mut self.deny, &other.deny),
        ] {
            for r in theirs {
                if !mine.contains(r) {
                    mine.push(r.clone());
                }
            }
        }
    }

    /// Problems that make the section unusable, as manifest errors.
    pub fn validate(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (list, rules) in [
            ("allow", &self.allow),
            ("ask", &self.ask),
            ("deny", &self.deny),
        ] {
            for r in rules {
                if let Err(why) = check_rule(r) {
                    out.push(format!("permissions.{list}: rule {r:?} {why}"));
                }
            }
        }
        out
    }
}

/// `Tool` or `Tool(specifier)`.
fn check_rule(rule: &str) -> Result<(), &'static str> {
    if rule.trim().is_empty() {
        return Err("is empty");
    }
    if rule.trim() != rule || rule.contains(['\n', '\r']) {
        return Err("has surrounding whitespace or a line break");
    }
    match rule.split_once('(') {
        None if rule.contains(')') => Err("has a ')' without a '('"),
        None => Ok(()),
        Some(("", _)) => Err("has no tool name before '('"),
        Some((_, rest)) if !rest.ends_with(')') => Err("is missing its closing ')'"),
        Some(_) => Ok(()),
    }
}

/// `(tool, specifier)` of a rule.
pub fn split_rule(rule: &str) -> (&str, Option<&str>) {
    match rule.split_once('(') {
        Some((tool, rest)) => (tool.trim(), Some(rest.strip_suffix(')').unwrap_or(rest))),
        None => (rule.trim(), None),
    }
}

/// What `list-targets` shows for a tool at a scope.
pub fn support(target: &str, scope: Scope) -> &'static str {
    match target {
        "claude-code" => "allow,ask,deny",
        "gemini-cli" => "allow,deny",
        "codex" if scope == Scope::User => "allow,ask,deny (shell)",
        _ => "-",
    }
}

/// A shell command rule as a word prefix: `Bash(npm test:*)` and
/// `Bash(npm test *)` are the prefix `npm test`; `Bash(git status)` is the
/// exact command (`exact`). `None` when the specifier has a wildcard in the
/// middle or shell syntax a prefix can't hold.
pub struct Prefix {
    pub words: Vec<String>,
    /// The rule named one command, where the tool matches by prefix.
    pub exact: bool,
}

pub fn shell_prefix(spec: &str) -> Option<Prefix> {
    let (body, exact) = match spec.strip_suffix(":*").or_else(|| spec.strip_suffix(" *")) {
        Some(b) => (b, false),
        None => (spec, true),
    };
    let words: Vec<String> = body.split_whitespace().map(str::to_string).collect();
    let bad = |w: &String| {
        w.contains([
            '*', '?', '|', ';', '&', '<', '>', '$', '`', '(', ')', '"', '\'', '\\',
        ])
    };
    if words.is_empty() || words.iter().any(bad) {
        return None;
    }
    Some(Prefix { words, exact })
}

/// Gemini CLI's tool names for Claude Code's, when a rule names the whole tool.
fn gemini_tools(tool: &str) -> &'static [&'static str] {
    match tool {
        "Bash" => &["run_shell_command"],
        "Read" => &["read_file"],
        "Write" => &["write_file"],
        "Edit" | "MultiEdit" => &["replace"],
        "WebFetch" => &["web_fetch"],
        _ => &[],
    }
}

/// The Gemini CLI entries for a rule (empty when it can't be expressed) and,
/// when it can't, why.
pub fn gemini_entries(rule: &str, allow: bool) -> Result<Vec<String>, String> {
    let (tool, spec) = split_rule(rule);
    let names = gemini_tools(tool);
    if names.is_empty() {
        return Err(format!("{tool} has no Gemini CLI tool"));
    }
    match spec {
        None | Some("" | "*") => Ok(names.iter().map(|n| (*n).to_string()).collect()),
        Some(spec) if tool == "Bash" => match shell_prefix(spec) {
            Some(p) if p.exact && allow => Err(
                "Gemini CLI matches shell commands by prefix, so this exact command would allow more"
                    .into(),
            ),
            Some(p) => Ok(vec![format!("run_shell_command({})", p.words.join(" "))]),
            None => Err("Gemini CLI takes only a command prefix".into()),
        },
        Some(_) => Err("Gemini CLI has no per-path or per-domain rules".into()),
    }
}

/// Claude Code's rule for a Gemini CLI entry.
pub fn from_gemini(entry: &str) -> Option<String> {
    if let Some(cmd) = entry
        .strip_prefix("run_shell_command(")
        .and_then(|r| r.strip_suffix(')'))
    {
        return Some(format!("Bash({}:*)", cmd.trim()));
    }
    Some(
        match entry {
            "run_shell_command" => "Bash",
            "read_file" => "Read",
            "write_file" => "Write",
            "replace" => "Edit",
            "web_fetch" => "WebFetch",
            _ => return None,
        }
        .to_string(),
    )
}

/// Why a rule can't go to Codex's rules file, or its command words.
pub fn codex_pattern(rule: &str, decision_allows: bool) -> Result<Vec<String>, String> {
    let (tool, spec) = split_rule(rule);
    if tool != "Bash" {
        return Err(format!("Codex rules cover shell commands only, not {tool}"));
    }
    let Some(spec) = spec.filter(|s| !s.is_empty() && *s != "*") else {
        return Err("Codex rules need a command".into());
    };
    match shell_prefix(spec) {
        Some(p) if p.exact && decision_allows => Err(
            "Codex matches a command by its first words, so this exact command would allow more"
                .into(),
        ),
        Some(p) => Ok(p.words),
        None => Err("Codex takes only a command prefix".into()),
    }
}

/// The contents of kitbag's Codex rules file.
pub fn codex_rules(
    profile: &str,
    p: &Permissions,
    mut skipped: impl FnMut(&str, String),
) -> String {
    let mut out = format!(
        "# Written by kitbag from the permissions of profile {profile:?}. Edits are overwritten.\n"
    );
    for (list, rules, decision, allows) in [
        ("allow", &p.allow, "allow", true),
        ("ask", &p.ask, "prompt", false),
        ("deny", &p.deny, "forbidden", false),
    ] {
        for r in rules {
            match codex_pattern(r, allows) {
                Ok(words) => {
                    let pattern = words
                        .iter()
                        .map(|w| format!("{w:?}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push_str(&format!(
                        "prefix_rule(pattern = [{pattern}], decision = \"{decision}\")\n"
                    ));
                }
                Err(why) => skipped(&format!("{list} {r}"), why),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_checked() {
        let p = Permissions {
            allow: vec!["Bash(npm test:*)".into(), "Read".into()],
            ask: vec!["Bash(git push".into()],
            deny: vec!["".into(), "(x)".into()],
        };
        assert_eq!(p.validate().len(), 3);
    }

    #[test]
    fn prefixes() {
        assert_eq!(shell_prefix("npm test:*").unwrap().words, ["npm", "test"]);
        assert!(shell_prefix("git status").unwrap().exact);
        assert!(shell_prefix("rm -rf *").is_some_and(|p| !p.exact));
        assert!(shell_prefix("curl * | sh").is_none());
    }
}

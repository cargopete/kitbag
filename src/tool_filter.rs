//! Portable MCP tool allow / deny lists (`tools_allow` / `tools_deny`), and
//! each tool's own spelling of them.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::adapters::common::string_list;
use crate::adapters::{Scope, Work};
use crate::model::{McpServer, Profile};

/// How a plan line says a restriction in the profile does not hold in a tool.
const LOOSER: &str = "tools stay more permissive than the profile";
const MAYBE_LOOSER: &str = "tools may stay more permissive than the profile";
const TAKES_OWN: &str = "takes denied tools out of the entry's own allow list";

/// Written for Hermes in place of `include: []`, which releases up to
/// v2026.8.19 read as no filter. No tool has this name.
const HERMES_NONE: &str = "kitbag-allows-no-tools";
const NO_TOOLS: &str = "no tool of the server is allowed";

/// Where a tool keeps the two lists, as its documentation (one page each,
/// checked 2026-12-02) shows them. A tool with no [`Dialect`] has no key kitbag
/// translates to.
pub struct Dialect {
    /// Path of the allow list inside a server entry.
    allow: Option<&'static [&'static str]>,
    deny: Option<&'static [&'static str]>,
    globs: bool,
    /// The docs don't say deny wins (or say allow does), so denied tools are
    /// also taken out of the allow list.
    prune: bool,
}

const fn keys(
    allow: Option<&'static [&'static str]>,
    deny: Option<&'static [&'static str]>,
    globs: bool,
    prune: bool,
) -> Dialect {
    Dialect {
        allow,
        deny,
        globs,
        prune,
    }
}

// https://learn.chatgpt.com/docs/config-file/config-reference
const CODEX: Dialect = keys(
    Some(&["enabled_tools"]),
    Some(&["disabled_tools"]),
    false,
    false,
);
// https://geminicli.com/docs/tools/mcp-server/
const GEMINI: Dialect = keys(
    Some(&["includeTools"]),
    Some(&["excludeTools"]),
    false,
    false,
);
// https://antigravity.google/docs/mcp
const ANTIGRAVITY: Dialect = keys(
    Some(&["enabledTools"]),
    Some(&["disabledTools"]),
    false,
    true,
);
// https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers
const COPILOT: Dialect = keys(Some(&["tools"]), None, false, true);
// https://hermes-agent.nousresearch.com/docs/reference/mcp-config-reference
const HERMES: Dialect = keys(
    Some(&["tools", "include"]),
    Some(&["tools", "exclude"]),
    true,
    true,
);
// https://roocodeinc.github.io/Roo-Code/features/mcp/using-mcp-in-roo
const ROO: Dialect = keys(None, Some(&["disabledTools"]), false, false);
// https://code.claude.com/docs/en/permissions: not in the server entry but in
// settings.json `permissions.deny`; see the Claude Code adapter.
const CLAUDE: Dialect = keys(None, Some(&["permissions", "deny"]), true, false);

pub fn dialect(target: &str) -> Option<&'static Dialect> {
    Some(match target {
        "claude-code" => &CLAUDE,
        "codex" => &CODEX,
        "gemini-cli" => &GEMINI,
        "antigravity" => &ANTIGRAVITY,
        "copilot" => &COPILOT,
        "hermes" => &HERMES,
        "roo" => &ROO,
        _ => return None,
    })
}

/// What `list-targets` shows for a tool at a scope.
pub fn support(target: &str, scope: Scope) -> &'static str {
    match target {
        "claude-code" => "deny,* glob",
        // Copilot's `tools` is written to its own user file only.
        "copilot" if scope == Scope::Project => "-",
        "copilot" => "allow",
        "hermes" if scope == Scope::Project => "-",
        "hermes" => "allow,deny,glob",
        "codex" | "gemini-cli" | "antigravity" => "allow,deny",
        "roo" => "deny",
        _ => "-",
    }
}

pub fn wanted(s: &McpServer) -> bool {
    !s.tools_allow.is_empty() || !s.tools_deny.is_empty()
}

/// Can some name match both patterns?
fn overlap(a: &str, b: &str) -> bool {
    fn go(a: &[char], b: &[char]) -> bool {
        match (a.first(), b.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&a[1..], b) || (!b.is_empty() && go(a, &b[1..])),
            (_, Some('*')) => go(a, &b[1..]) || (!a.is_empty() && go(&a[1..], b)),
            (Some(x), Some(y)) => (x == y || *x == '?' || *y == '?') && go(&a[1..], &b[1..]),
            _ => false,
        }
    }
    let chars = |s: &str| s.chars().collect::<Vec<_>>();
    go(&chars(a), &chars(b))
}

fn denied(tool: &str, deny: &[String]) -> bool {
    deny.iter().any(|d| overlap(tool, d))
}

fn quoted(list: &[String]) -> String {
    list.iter()
        .map(|t| format!("'{t}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A server's filters as one tool can hold them.
#[derive(Debug, Default, PartialEq)]
pub struct Translation {
    /// `None`: no allow list is written. `Some([])`: no tool is allowed.
    pub allow: Option<Vec<String>>,
    pub deny: Vec<String>,
    /// What the tool can't hold, for the plan.
    pub problems: Vec<String>,
}

pub fn translate(target: &str, d: &Dialect, s: &McpServer) -> Translation {
    translate_over(target, d, s, None)
}

/// [`translate`] onto an entry with an allow list of its own (`own`), which a
/// tool without a deny list can still have denied tools taken out of.
fn translate_over(target: &str, d: &Dialect, s: &McpServer, own: Option<&[String]>) -> Translation {
    let mut t = Translation::default();
    let split = |list: &[String]| -> (Vec<String>, Vec<String>) {
        list.iter().cloned().partition(|p| d.globs || !is_glob(p))
    };
    if !s.tools_allow.is_empty() {
        if d.allow.is_none() {
            t.problems.push(format!(
                "unsupported: {target} has no documented allow list for tools_allow; every tool not denied stays available; {LOOSER}"
            ));
        } else {
            let (mut ok, globs) = split(&s.tools_allow);
            if ok.is_empty() {
                t.problems.push(format!(
                    "unsupported: {target} documents no globs, so tools_allow ({}) is not written; the profile does not restrict the server to it here; {LOOSER}",
                    quoted(&globs)
                ));
            } else {
                if !globs.is_empty() {
                    t.problems.push(format!(
                        "unsupported: {target} documents no globs, so {} in tools_allow is left out; fewer tools are allowed than written",
                        quoted(&globs)
                    ));
                }
                if d.prune {
                    let (gone, left): (Vec<_>, Vec<_>) =
                        ok.iter().cloned().partition(|a| denied(a, &s.tools_deny));
                    // Antigravity's docs don't say what an empty list does, so
                    // there both lists go in as written.
                    if left.is_empty() && !matches!(target, "copilot" | "hermes") {
                        t.problems.push(format!(
                            "unsupported: every tool in tools_allow is also denied and {target}'s docs don't say which list wins; check it in the tool, since {MAYBE_LOOSER}"
                        ));
                    } else {
                        let wide: Vec<String> = gone.into_iter().filter(|g| is_glob(g)).collect();
                        if !wide.is_empty() {
                            t.problems.push(format!(
                                "{} in tools_allow overlaps tools_deny, which {target} can't apply on top of it, so it is left out; fewer tools are allowed than written",
                                quoted(&wide)
                            ));
                        }
                        ok = left;
                        if ok.is_empty() && target == "hermes" {
                            t.problems.push(format!(
                                "tools_deny covers all of tools_allow, so {NO_TOOLS}; written as include: ['{HERMES_NONE}'], since Hermes releases up to v2026.8.19 read an empty list as no filter"
                            ));
                        }
                    }
                }
                t.allow = Some(ok);
            }
        }
    }
    if !s.tools_deny.is_empty() {
        // With no deny globs, an empty allow list is how to say no tools.
        // Antigravity's is unconfirmed, so it doesn't replace a profile's list.
        let none = !d.globs
            && d.allow.is_some()
            && s.tools_deny.iter().any(|d| d == "*")
            && !(target == "antigravity" && t.allow.is_some());
        if none {
            if t.allow.is_none() {
                // An unwritten glob allow list no longer leaves anything open.
                t.problems.clear();
                if own.is_some_and(|o| !o.is_empty()) {
                    t.problems.push(TAKES_OWN.to_string());
                }
            }
            if target == "antigravity" {
                t.problems.push(format!(
                    "unsupported: antigravity's docs don't say what an empty enabledTools list does; it is written to mean no tools, so check it in the tool, since {MAYBE_LOOSER}"
                ));
            }
            t.allow = Some(Vec::new());
            if d.deny.is_some() {
                t.deny = split(&s.tools_deny).0;
            }
        } else if d.deny.is_some() {
            let (mut ok, mut bad) = split(&s.tools_deny);
            if target == "claude-code" {
                let (b, o): (Vec<_>, Vec<_>) =
                    ok.into_iter().partition(|p| p.contains(['?', '(', ')']));
                ok = o;
                bad.extend(b);
            }
            if !bad.is_empty() {
                t.problems.push(format!(
                    "unsupported: {target} can't express {} in tools_deny; the tools it matches are NOT denied; {LOOSER}",
                    quoted(&bad)
                ));
            }
            t.deny = ok;
        } else if t.allow.is_none() {
            if let Some(own) = own {
                let left: Vec<String> = own
                    .iter()
                    .filter(|a| !denied(a, &s.tools_deny))
                    .cloned()
                    .collect();
                if left.len() < own.len() {
                    t.problems.push(TAKES_OWN.to_string());
                    t.allow = Some(left);
                }
            } else {
                t.problems.push(format!(
                    "unsupported: {target} has no documented deny list, and with no allow list to take them out of, the tools in tools_deny are NOT denied; {LOOSER}"
                ));
            }
        }
    }
    // With an include list written, Hermes never reads exclude.
    if target == "hermes" && t.allow.is_none() {
        let globs: Vec<String> = t.deny.iter().filter(|p| is_glob(p)).cloned().collect();
        if !globs.is_empty() {
            t.problems.push(format!(
                "{} in tools_deny needs a Hermes release after v2026.7.20; older ones match it literally and deny nothing; {MAYBE_LOOSER}",
                quoted(&globs)
            ));
        }
    }
    t
}

/// The plan line for a server whose filters a tool gets none of.
pub fn note_unsupported(work: &mut Work, target: &str, name: &str, s: &McpServer) {
    if wanted(s) {
        work.warn(
            target,
            format!(
                "MCP server '{name}': tool filter unsupported: {target} has no documented key for tools_allow / tools_deny that kitbag writes; the server is written with NO tool restriction from the profile; {LOOSER}"
            ),
        );
    }
}

fn set(def: &mut Map<String, Value>, path: &[&str], list: &[String]) {
    match path {
        [key] => {
            def.insert((*key).into(), json!(list));
        }
        [table, key] => {
            let t = def.entry(*table).or_insert_with(|| json!({}));
            if let Value::Object(t) = t {
                t.insert((*key).into(), json!(list));
            }
        }
        _ => {}
    }
}

fn get<'v>(def: &'v Map<String, Value>, path: &[&str]) -> Option<&'v Value> {
    match path {
        [key] => def.get(*key),
        [table, key] => def.get(*table)?.get(*key),
        _ => None,
    }
}

/// The allow list at `path`, `Some([])` meaning no tool.
fn allow_list<'v>(
    target: &str,
    def: &'v Map<String, Value>,
    path: &[&str],
) -> Option<Cow<'v, [Value]>> {
    let a = get(def, path)?.as_array()?;
    Some(
        if target == "hermes" && a.iter().any(|t| t == HERMES_NONE) {
            a.iter().filter(|t| *t != HERMES_NONE).cloned().collect()
        } else {
            Cow::Borrowed(a.as_slice())
        },
    )
}

fn set_allow(target: &str, def: &mut Map<String, Value>, path: &[&str], list: &[String]) {
    if target == "hermes" && list.is_empty() {
        set(def, path, &[HERMES_NONE.to_string()]);
    } else {
        set(def, path, list);
    }
}

/// Put `s`'s filters into `def`, `target`'s server entry, and say in the plan
/// what could not be.
pub fn write(
    work: &mut Work,
    target: &str,
    name: &str,
    s: &McpServer,
    def: &mut Map<String, Value>,
) {
    write_over(work, target, name, s, def, None);
}

/// The allow list a Copilot entry names itself, for [`write_over`]. `None`
/// also when it holds a denied tool but `--no-overwrite` keeps it that way.
pub fn own_list(cur: Option<&Value>, s: &McpServer, overwrite: bool) -> Option<Vec<String>> {
    let tools = cur?.get("tools").filter(|t| t.is_array())?;
    let list = string_list(Some(tools));
    let kept = !overwrite && list.iter().any(|t| denied(t, &s.tools_deny));
    (!kept && !list.iter().any(|t| t == "*")).then_some(list)
}

/// [`write()`] onto an entry whose own allow list is `own`.
pub fn write_over(
    work: &mut Work,
    target: &str,
    name: &str,
    s: &McpServer,
    def: &mut Map<String, Value>,
    own: Option<&[String]>,
) {
    let Some(d) = dialect(target).filter(|_| wanted(s)) else {
        return;
    };
    let t = translate_over(target, d, s, own);
    for p in t.problems {
        work.warn(target, format!("MCP server '{name}': tool filter {p}"));
    }
    if let (Some(path), Some(allow)) = (d.allow, &t.allow) {
        set_allow(target, def, path, allow);
    }
    if let Some(path) = d.deny.filter(|_| !t.deny.is_empty()) {
        set(def, path, &t.deny);
    }
}

/// Combine the filters about to be written (`want`) with those already in the
/// entry: the user's denied tools stay denied, and their other settings in a
/// shared table stay. Returns what the plan should say.
pub fn fold(target: &str, cur: &Map<String, Value>, want: &mut Map<String, Value>) -> Vec<String> {
    let mut said = Vec::new();
    let Some(d) = dialect(target).filter(|_| target != "claude-code") else {
        return said;
    };
    let paths = [d.allow, d.deny];
    if !paths.iter().flatten().any(|p| get(want, p).is_some()) {
        return said;
    }
    if let Some([table, _]) = d.allow
        && let (Some(Value::Object(have)), Some(Value::Object(add))) =
            (cur.get(*table), want.get(*table))
    {
        let mut merged = have.clone();
        merged.extend(add.clone());
        want.insert((*table).into(), Value::Object(merged));
    }
    let mut deny = Vec::new();
    if let Some(path) = d.deny {
        deny = string_list(get(cur, path));
        union(&mut deny, &string_list(get(want, path)));
        if !deny.is_empty() {
            set(want, path, &deny);
        }
    }
    let Some(path) = d.allow else { return said };
    let strings = |a: Cow<[Value]>| string_list(Some(&Value::Array(a.into_owned())));
    let had = allow_list(target, cur, path);
    // `[]` is no tools, so adding to it widens too.
    let none = had.as_ref().is_some_and(|a| a.is_empty());
    let old = had.map(strings).unwrap_or_default();
    let new = allow_list(target, want, path).map(strings);
    if let Some(new) = &new
        && (none || !old.is_empty())
        && old != ["*"]
        && new.iter().any(|t| !old.contains(t))
    {
        said.push(format!(
            "replaces the allow list the entry had ({}) with the profile's ({})",
            if none {
                "none".to_string()
            } else {
                quoted(&old)
            },
            quoted(new)
        ));
    }
    let allow = new.unwrap_or_else(|| old.clone());
    if d.prune && !deny.is_empty() && !allow.is_empty() {
        let left: Vec<String> = allow
            .iter()
            .filter(|a| !denied(a, &deny))
            .cloned()
            .collect();
        if left.len() < allow.len() {
            if !left.is_empty() || target == "hermes" {
                said.push(if left.is_empty() {
                    format!("takes denied tools out of the allow list, so {NO_TOOLS}")
                } else {
                    "takes denied tools out of the allow list".to_string()
                });
                set_allow(target, want, path, &left);
            } else {
                said.push(format!(
                    "unsupported: every allowed tool is also denied and {target}'s docs don't say which list wins; check it in the tool, since {MAYBE_LOOSER}"
                ));
            }
        }
    }
    said
}

/// Read the filters of `target`'s server entry back into `s`.
pub fn read(target: &str, def: &Map<String, Value>, s: &mut McpServer) {
    let Some(d) = dialect(target).filter(|_| target != "claude-code") else {
        return;
    };
    if let Some(path) = d.deny {
        s.tools_deny = string_list(get(def, path));
    }
    if let Some(path) = d.allow
        && let Some(a) = allow_list(target, def, path)
    {
        let list = string_list(Some(&Value::Array(a.to_vec())));
        // `[]` is no tools: stated by the Codex and Gemini CLI source, and the
        // stricter reading where unconfirmed (Antigravity).
        if a.is_empty() {
            union(&mut s.tools_deny, &["*".to_string()]);
        } else if !(target == "copilot" && list.iter().any(|t| t == "*")) {
            s.tools_allow = list;
        }
    }
}

/// The server segment of a Claude Code `mcp__<server>__<tool>` rule. `None`
/// when the name would make a rule cover other servers too, or none: Claude
/// Code renames characters such as spaces in its tool names.
pub fn claude_server(name: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    if !name.chars().all(plain) || name.contains("__") || name.ends_with('_') {
        return None;
    }
    Some(name.replace('.', "_"))
}

pub fn is_glob(pattern: &str) -> bool {
    pattern.contains(['*', '?'])
}

/// Add the entries of `more` that `list` lacks.
pub fn union(list: &mut Vec<String>, more: &[String]) {
    for m in more {
        if !list.contains(m) {
            list.push(m.clone());
        }
    }
}

/// Carry `old`'s tool filters into a fresh capture. A tool may hold only part
/// of them (no globs, no allow list), so deny lists add up, and the old allow
/// list stays when none was captured, or each captured one is just what its
/// tool holds of the old. Any other difference is the user's edit.
pub fn keep(new: &mut Profile, old: &Profile, seen: &BTreeMap<String, Gathered>) {
    let same = |a: &[String], b: &[String]| {
        a.iter().all(|t| b.contains(t)) && b.iter().all(|t| a.contains(t))
    };
    for (name, s) in &mut new.mcp_servers {
        let Some(o) = old.mcp_servers.get(name) else {
            continue;
        };
        let unchanged = seen.get(name).is_some_and(|g| {
            g.held.iter().all(|(target, list)| {
                dialect(target)
                    .and_then(|d| translate(target, d, o).allow)
                    .is_some_and(|held| same(&held, list))
            })
        });
        if s.tools_allow.is_empty() || unchanged {
            s.tools_allow.clone_from(&o.tools_allow);
        }
        let mut deny = o.tools_deny.clone();
        union(&mut deny, &s.tools_deny);
        s.tools_deny = deny;
    }
}

/// The filters one capture of several tools found for a server.
#[derive(Debug, Default)]
pub struct Gathered {
    allow: Vec<String>,
    deny: Vec<String>,
    /// Each allow list found, by the tool that had it.
    held: Vec<(String, Vec<String>)>,
}

impl Gathered {
    /// Take `server`'s filters as `target` had them, so tools that differ only
    /// in them stay one server. Returns false when it has an allow list unlike
    /// an earlier one.
    pub fn take(&mut self, target: &str, server: &mut McpServer) -> bool {
        union(&mut self.deny, &std::mem::take(&mut server.tools_deny));
        let allow = std::mem::take(&mut server.tools_allow);
        if !allow.is_empty() {
            self.held.push((target.to_string(), allow.clone()));
        }
        if self.allow.is_empty() {
            self.allow = allow;
            return true;
        }
        allow.is_empty() || allow == self.allow
    }

    pub fn put(&self, server: &mut McpServer) {
        server.tools_allow.clone_from(&self.allow);
        server.tools_deny.clone_from(&self.deny);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(allow: &[&str], deny: &[&str]) -> McpServer {
        let own = |l: &[&str]| l.iter().map(|t| t.to_string()).collect();
        McpServer {
            tools_allow: own(allow),
            tools_deny: own(deny),
            ..Default::default()
        }
    }

    #[test]
    fn overlapping_patterns() {
        assert!(overlap("get_*", "*_secret"));
        assert!(overlap("delete_repo", "delete_*"));
        assert!(!overlap("get_*", "delete_*"));
    }

    #[test]
    fn exact_name_tools_report_globs() {
        let t = translate(
            "codex",
            &CODEX,
            &server(&["read", "get_*"], &["rm", "del_*"]),
        );
        assert_eq!(t.allow, Some(vec!["read".to_string()]));
        assert_eq!(t.deny, ["rm"]);
        assert_eq!(t.problems.len(), 2);
        assert!(t.problems[1].contains("NOT denied"));
    }

    #[test]
    fn deny_beats_allow_where_the_tool_would_not() {
        let t = translate(
            "hermes",
            &HERMES,
            &server(&["get_*", "list", "rm"], &["*_key", "rm"]),
        );
        assert_eq!(t.allow, Some(vec!["list".to_string()]));
        let t = translate("copilot", &COPILOT, &server(&["get_*"], &["*"]));
        assert_eq!(t.allow, Some(vec![]));
        assert!(t.problems.is_empty(), "{:?}", t.problems);
        let t = translate("copilot", &COPILOT, &server(&["a", "b"], &["b*"]));
        assert_eq!(t.allow, Some(vec!["a".to_string()]));
        assert!(t.problems.is_empty(), "{:?}", t.problems);
    }

    #[test]
    fn the_users_denials_survive() {
        let cur = json!({"tools": {"include": ["a", "b"], "resources": false}});
        let mut want = json!({"tools": {"exclude": ["b"]}});
        let said = fold(
            "hermes",
            cur.as_object().unwrap(),
            want.as_object_mut().unwrap(),
        );
        assert_eq!(
            want,
            json!({"tools": {"include": ["a"], "exclude": ["b"], "resources": false}})
        );
        assert_eq!(said.len(), 1);
        let cur = json!({"excludeTools": ["mine"]});
        let mut want = json!({"excludeTools": ["theirs"]});
        fold(
            "gemini-cli",
            cur.as_object().unwrap(),
            want.as_object_mut().unwrap(),
        );
        assert_eq!(want, json!({"excludeTools": ["mine", "theirs"]}));
    }
}

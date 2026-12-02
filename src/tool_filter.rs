//! Portable MCP tool allow / deny lists (`tools_allow` / `tools_deny`), and
//! each tool's own spelling of them.

use serde_json::{Map, Value, json};

use crate::adapters::common::string_list;
use crate::adapters::{Scope, Work};
use crate::model::{McpServer, Profile};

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
    let mut t = Translation::default();
    let split = |list: &[String]| -> (Vec<String>, Vec<String>) {
        list.iter().cloned().partition(|p| d.globs || !is_glob(p))
    };
    if !s.tools_allow.is_empty() {
        if d.allow.is_none() {
            t.problems.push(format!(
                "unsupported: {target} has no documented allow list for tools_allow; every tool not denied stays available"
            ));
        } else {
            let (mut ok, globs) = split(&s.tools_allow);
            if ok.is_empty() {
                t.problems.push(format!(
                    "unsupported: {target} documents no globs, so tools_allow ({}) is not written; the profile does not restrict the server to it here",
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
                    // Only Copilot ("" for none) and Hermes read an empty list
                    // as "no tools"; elsewhere both lists go in as written.
                    if left.is_empty() && !matches!(target, "copilot" | "hermes") {
                        t.problems.push(format!(
                            "unsupported: every tool in tools_allow is also denied and {target}'s docs don't say which list wins; check it in the tool"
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
                    }
                }
                t.allow = Some(ok);
            }
        }
    }
    if !s.tools_deny.is_empty() {
        if d.deny.is_some() {
            let (mut ok, mut bad) = split(&s.tools_deny);
            if target == "claude-code" {
                let (b, o): (Vec<_>, Vec<_>) =
                    ok.into_iter().partition(|p| p.contains(['?', '(', ')']));
                ok = o;
                bad.extend(b);
            }
            if !bad.is_empty() {
                t.problems.push(format!(
                    "unsupported: {target} can't express {} in tools_deny; the tools it matches are NOT denied",
                    quoted(&bad)
                ));
            }
            t.deny = ok;
        } else if t.allow.is_none() {
            t.problems.push(format!(
                "unsupported: {target} has no documented deny list, and with no allow list to take them out of, the tools in tools_deny are NOT denied"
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
                "MCP server '{name}': tool filter unsupported: {target} has no documented key for tools_allow / tools_deny that kitbag writes; the server is written with NO tool restriction from the profile"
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

/// Put `s`'s filters into `def`, `target`'s server entry, and say in the plan
/// what could not be.
pub fn write(
    work: &mut Work,
    target: &str,
    name: &str,
    s: &McpServer,
    def: &mut Map<String, Value>,
) {
    let Some(d) = dialect(target).filter(|_| wanted(s)) else {
        return;
    };
    let t = translate(target, d, s);
    for p in t.problems {
        work.warn(target, format!("MCP server '{name}': tool filter {p}"));
    }
    if let (Some(path), Some(allow)) = (d.allow, &t.allow) {
        set(def, path, allow);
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
    let old = string_list(get(cur, path));
    let new = get(want, path).map(|v| string_list(Some(v)));
    if let Some(new) = &new
        && !old.is_empty()
        && old != ["*"]
        && new.iter().any(|t| !old.contains(t))
    {
        said.push(format!(
            "replaces the allow list the entry had ({}) with the profile's ({})",
            quoted(&old),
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
                said.push("takes denied tools out of the allow list".to_string());
                set(want, path, &left);
            } else {
                said.push(format!(
                    "unsupported: every allowed tool is also denied and {target}'s docs don't say which list wins; check it in the tool"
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
        && let Some(Value::Array(a)) = get(def, path)
    {
        let list = string_list(get(def, path));
        if a.is_empty() && matches!(target, "copilot" | "hermes") {
            union(&mut s.tools_deny, &["*".to_string()]);
        } else if !(target == "copilot" && list.iter().any(|t| t == "*")) {
            s.tools_allow = list;
        }
    }
}

/// The server segment of a Claude Code `mcp__<server>__<tool>` rule. `None`
/// when the name would make a rule cover other servers too, or none.
pub fn claude_server(name: &str) -> Option<String> {
    if name.contains("__") || name.ends_with('_') {
        return None;
    }
    Some(name.replace('.', "_"))
}

/// Does `name` match `pattern`, where `*` is any run and `?` any one character?
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    let (mut i, mut j) = (0, 0);
    let mut star = None;
    while j < n.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if let Some((s, m)) = star {
            i = s + 1;
            j = m + 1;
            star = Some((s, m + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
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
/// of them (no globs, no allow list), so what it lacks is not a removal: deny
/// lists add up, and a captured allow list that adds nothing keeps the old one.
pub fn keep(new: &mut Profile, old: &Profile) {
    for (name, s) in &mut new.mcp_servers {
        let Some(o) = old.mcp_servers.get(name) else {
            continue;
        };
        if s.tools_allow.iter().all(|t| o.tools_allow.contains(t)) {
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
}

impl Gathered {
    /// Take `server`'s filters, so tools that differ only in them stay one
    /// server. Returns false when it has an allow list unlike an earlier one.
    pub fn take(&mut self, server: &mut McpServer) -> bool {
        union(&mut self.deny, &std::mem::take(&mut server.tools_deny));
        let allow = std::mem::take(&mut server.tools_allow);
        if self.allow.is_empty() {
            self.allow = allow;
            return true;
        }
        allow.is_empty() || allow == self.allow
    }

    pub fn put(self, server: &mut McpServer) {
        server.tools_allow = self.allow;
        server.tools_deny = self.deny;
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

    #[test]
    fn globs() {
        assert!(glob_match("delete_*", "delete_repo"));
        assert!(glob_match("*_repo", "delete_repo"));
        assert!(glob_match("a*b*c", "axxbyyc"));
        assert!(glob_match("get_?", "get_a"));
        assert!(glob_match("*", ""));
        assert!(!glob_match("delete_*", "get_repo"));
        assert!(!glob_match("get_?", "get_ab"));
        assert!(!glob_match("get", "get_repo"));
    }
}

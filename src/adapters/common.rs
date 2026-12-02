//! Building blocks shared by adapters.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde_json::{Map, Value, json};

use super::{ApplyOptions, Captured, Env, SecretsMode, Work};
use crate::edit::block;
use crate::edit::json::JsonDoc;
use crate::frontmatter;
use crate::model::{
    Agent, Command, McpServer, OutputStyle, Profile, Rule, RuleMode, Skill, SkillFile, Transport,
    is_valid_name,
};
use crate::plan_fs::{decode_text, join_rel, read_opt, subdirs, walk_confined, walk_files};
use crate::policy;
use crate::profile_io::{
    MAX_FILE_BYTES, MAX_SKILL_FILES, command_from_markdown, max_file_size, rule_from_markdown,
    skill_description,
};
use crate::secrets::{
    RefStyle, has_redaction_marker, has_ref, is_redacted_form_of, normalize_refs, redact_text,
    render_refs,
};

/// Suffix of the managed block holding folded rules.
pub const RULES_BLOCK_SUFFIX: &str = ":rules";

// ---------------------------------------------------------------------------
// Applying

/// Write a whole file kitbag owns (one rule / command / skill file).
/// Returns whether the plan writes it.
pub fn write_owned(
    work: &mut Work,
    path: &Path,
    content: &[u8],
    opts: &ApplyOptions,
    target: &str,
    label: &str,
) -> Result<bool> {
    let cur = work.fs.read_bytes(path)?;
    if cur.as_deref() == Some(content) || cur.as_deref().is_some_and(|c| same_markdown(c, content))
    {
        return Ok(false);
    }
    if cur.is_some() && !opts.overwrite {
        work.warn(
            target,
            format!(
                "kept existing {label} ({}) because --no-overwrite was given",
                path.display()
            ),
        );
        return Ok(false);
    }
    if !check_redacted(work, path, cur.as_deref(), content, target) {
        return Ok(false);
    }
    work.fs.write(path, content.to_vec())?;
    Ok(true)
}

/// Write one command (or Codex prompt) file, noting it for `kitbag status`.
pub fn write_command(
    work: &mut Work,
    path: &Path,
    content: &[u8],
    opts: &ApplyOptions,
    target: &str,
    name: &str,
) -> Result<()> {
    if write_owned(
        work,
        path,
        content,
        opts,
        target,
        &format!("command '{name}'"),
    )? {
        work.changed_items
            .push((target.to_string(), format!("command {name}")));
        record_file(work, target, path, format!("command {name}"), content);
    }
    Ok(())
}

/// Write one custom agent file, noting it for `kitbag status`.
pub fn write_agent(
    work: &mut Work,
    path: &Path,
    content: &[u8],
    opts: &ApplyOptions,
    target: &str,
    name: &str,
) -> Result<()> {
    if write_owned(
        work,
        path,
        content,
        opts,
        target,
        &format!("agent '{name}'"),
    )? {
        work.changed_items
            .push((target.to_string(), format!("agent {name}")));
        record_file(work, target, path, format!("agent {name}"), content);
    }
    Ok(())
}

/// Write one output style file, noting it for `kitbag status`.
pub fn write_output_style(
    work: &mut Work,
    path: &Path,
    content: &[u8],
    opts: &ApplyOptions,
    target: &str,
    name: &str,
) -> Result<()> {
    let item = format!("output-style {name}");
    if write_owned(
        work,
        path,
        content,
        opts,
        target,
        &format!("output style '{name}'"),
    )? {
        work.changed_items.push((target.to_string(), item.clone()));
        record_file(work, target, path, item, content);
    }
    Ok(())
}

/// Note that the plan writes `content` to the file of `item`, for the state
/// records that later let a disabled item be removed again.
pub(super) fn record_file(
    work: &mut Work,
    target: &str,
    path: &Path,
    item: String,
    content: &[u8],
) {
    work.file_writes.push(super::FileWrite {
        target: target.to_string(),
        path: path.to_path_buf(),
        item,
        hash: Some(crate::sync::hash(&String::from_utf8_lossy(content))),
        files: BTreeMap::new(),
    });
}

/// Markdown files that differ only in frontmatter formatting (quoting, key
/// order) or surrounding whitespace are left alone, so re-applying a profile
/// to the tool it was captured from doesn't churn files.
fn same_markdown(a: &[u8], b: &[u8]) -> bool {
    markdown_matches(a, b, |x, y| x == y)
}

/// `cur` (on disk) and `want` (from the profile) compared with `eq` on the
/// trimmed text, or on frontmatter data plus trimmed body.
fn markdown_matches(cur: &[u8], want: &[u8], eq: impl Fn(&str, &str) -> bool) -> bool {
    let (Ok(a), Ok(b)) = (decode_text(cur.to_vec()), std::str::from_utf8(want)) else {
        return false;
    };
    let a = a.as_str();
    if eq(b.trim(), a.trim()) {
        return true;
    }
    if !a.starts_with("---") && !b.starts_with("---") {
        return false;
    }
    let (da, db) = (frontmatter::parse(a), frontmatter::parse(b));
    let clean = |m: &Map<String, Value>| -> Map<String, Value> {
        m.iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };
    values_match(
        &Value::Object(clean(&da.data)),
        &Value::Object(clean(&db.data)),
        &eq,
    ) && eq(db.body.trim(), da.body.trim())
}

/// `cur` and `want` have the same shape, and strings compare with `eq(want, cur)`.
fn values_match(cur: &Value, want: &Value, eq: &impl Fn(&str, &str) -> bool) -> bool {
    match (cur, want) {
        (Value::String(c), Value::String(w)) => eq(w, c),
        (Value::Array(c), Value::Array(w)) => {
            c.len() == w.len() && c.iter().zip(w).all(|(c, w)| values_match(c, w, eq))
        }
        (Value::Object(c), Value::Object(w)) => {
            c.len() == w.len()
                && c.iter()
                    .all(|(k, cv)| w.get(k).is_some_and(|wv| values_match(cv, wv, eq)))
        }
        (c, w) => c == w,
    }
}

/// Before writing profile content that holds redaction markers over `cur`:
/// if the profile copy is just the redacted form of what is on disk (a profile
/// applied back to the tool it was captured from), keep the file and say so;
/// otherwise warn that the markers will be written literally. Returns whether
/// to go ahead with the write.
pub(super) fn check_redacted(
    work: &mut Work,
    path: &Path,
    cur: Option<&[u8]>,
    want: &[u8],
    target: &str,
) -> bool {
    if !std::str::from_utf8(want).is_ok_and(has_redaction_marker) {
        return true;
    }
    match cur {
        Some(c) if markdown_matches(c, want, is_redacted_form_of) => {
            work.info(
                target,
                format!(
                    "kept {}: the profile holds a redacted copy of it ([REDACTED] where this file has the real values)",
                    path.display()
                ),
            );
            false
        }
        Some(_) => {
            work.warn(
                target,
                format!(
                    "{} will be replaced with profile content that contains [REDACTED] markers where capture removed secrets; restore the real values after applying (or keep your file with --no-overwrite)",
                    path.display()
                ),
            );
            true
        }
        None => {
            work.warn(
                target,
                format!(
                    "{} will contain [REDACTED] markers where capture removed secrets; fill in the real values after applying",
                    path.display()
                ),
            );
            true
        }
    }
}

/// A command as the skill a tool's own migration turns it into: a folder
/// named for the command with a `SKILL.md` that holds its prompt. With
/// `explicit_only` the skill also carries the command's `argument-hint` and
/// `disable-model-invocation: true`, VS Code's mapping of a prompt file, so
/// the agent never loads it by itself.
pub fn command_as_skill(c: &Command, explicit_only: bool) -> Skill {
    let description = c
        .description
        .clone()
        .unwrap_or_else(|| format!("Instructions from the {} command", c.name));
    let mut entries = vec![
        ("name", Value::String(c.name.clone())),
        ("description", Value::String(description.clone())),
    ];
    if explicit_only {
        entries.push((
            "argument-hint",
            c.argument_hint.clone().map_or(Value::Null, Value::String),
        ));
        entries.push(("disable-model-invocation", Value::Bool(true)));
    }
    let text = frontmatter::render(&entries, &c.body);
    Skill {
        name: c.name.clone(),
        description: Some(description),
        files: vec![SkillFile {
            path: "SKILL.md".into(),
            content: text.into_bytes(),
            executable: false,
        }],
        ..Default::default()
    }
}

/// The profile's skills followed by its commands written as skills, for a
/// tool whose docs replace slash commands with skills. A command named like
/// a skill is skipped with a warning, and what a skill can't hold (an
/// arguments template, other frontmatter) is reported.
pub fn commands_as_skills(
    work: &mut Work,
    id: &str,
    tool: &str,
    skills: &[Skill],
    commands: &[Command],
    explicit_only: bool,
) -> Vec<Skill> {
    let mut out = skills.to_vec();
    for c in commands {
        if out.iter().any(|s| s.name == c.name) {
            work.warn(
                id,
                format!(
                    "command '{}' skipped: the profile already has a skill of that name, and {tool} has no commands to keep them apart",
                    c.name
                ),
            );
            continue;
        }
        let mut lost = Vec::new();
        if c.argument_hint.is_some() && !explicit_only {
            lost.push("argument-hint");
        }
        if !c.extra.is_empty() {
            lost.push("its other frontmatter");
        }
        if c.body.contains("$ARGUMENTS") || (1..=9).any(|n| c.body.contains(&format!("${n}"))) {
            lost.push("$ARGUMENTS and $1..$9 substitution");
        }
        if !lost.is_empty() {
            work.info(
                id,
                format!(
                    "command '{}' becomes a skill and loses {} (skills take no arguments template)",
                    c.name,
                    lost.join(", ")
                ),
            );
        }
        out.push(command_as_skill(c, explicit_only));
    }
    out
}

/// SKILL.md with the `name` / `description` frontmatter some tools require.
pub fn skill_with_required_frontmatter(skill: &Skill) -> Skill {
    let mut s = skill.clone();
    for f in &mut s.files {
        if f.path != "SKILL.md" {
            continue;
        }
        let text = String::from_utf8_lossy(&f.content).into_owned();
        let doc = frontmatter::parse(&text);
        if doc.data.contains_key("name") && doc.data.contains_key("description") {
            continue;
        }
        let mut data = doc.data.clone();
        data.entry("name")
            .or_insert_with(|| Value::String(skill.name.clone()));
        data.entry("description").or_insert_with(|| {
            Value::String(
                skill
                    .description
                    .clone()
                    .unwrap_or_else(|| format!("{} skill", skill.name)),
            )
        });
        // name and description first, everything else after.
        let mut entries: Vec<(&str, Value)> = vec![
            ("name", data["name"].clone()),
            ("description", data["description"].clone()),
        ];
        entries.extend(
            data.iter()
                .filter(|(k, _)| *k != "name" && *k != "description")
                .map(|(k, v)| (k.as_str(), v.clone())),
        );
        f.content = frontmatter::render(&entries, &doc.body).into_bytes();
    }
    s
}

/// Whether a file has an executable bit set (always false off Unix).
pub fn skill_file_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

pub fn write_skill(
    work: &mut Work,
    dir: &Path,
    skill: &Skill,
    opts: &ApplyOptions,
    target: &str,
) -> Result<()> {
    let main = dir.join("SKILL.md");
    let want = skill.main_file().map(|f| f.content.as_slice());
    let cur = work.fs.read_bytes(&main)?;
    let differs = match (cur.as_deref(), want) {
        (Some(c), Some(w)) => c != w && !markdown_matches(c, w, is_redacted_form_of),
        (c, w) => c != w,
    };
    if cur.is_some() && differs && !opts.overwrite {
        work.warn(
            target,
            format!(
                "kept existing skill '{}' ({}) because --no-overwrite was given",
                skill.name,
                dir.display()
            ),
        );
        return Ok(());
    }
    let mut wrote = false;
    for f in &skill.files {
        let path = join_rel(dir, &f.path);
        let cur = work.fs.read_bytes(&path)?;
        if f.path != "SKILL.md"
            && cur.is_some()
            && cur.as_deref() != Some(f.content.as_slice())
            && !opts.overwrite
        {
            work.warn(
                target,
                format!(
                    "kept existing skill file {} because --no-overwrite was given",
                    path.display()
                ),
            );
            continue;
        }
        // Same content, but the script lost its executable bit (Unix).
        if cfg!(unix)
            && f.executable
            && cur.as_deref() == Some(f.content.as_slice())
            && !work.fs.is_executable_planned(&path)
            && !skill_file_executable(&work.fs.real_path(&path)?)
        {
            work.fs.write(&path, f.content.clone())?;
            work.fs.mark_executable(&path)?;
            work.info(
                target,
                format!(
                    "{} is no longer executable; the executable bit is set again",
                    path.display()
                ),
            );
            wrote = true;
            continue;
        }
        if cur.as_deref() != Some(f.content.as_slice())
            && check_redacted(work, &path, cur.as_deref(), &f.content, target)
        {
            work.fs.write(&path, f.content.clone())?;
            if f.executable {
                work.fs.mark_executable(&path)?;
            }
            wrote = true;
        }
    }
    if wrote {
        work.changed_items
            .push((target.to_string(), format!("skill {}", skill.name)));
        let files: BTreeMap<String, String> = skill
            .files
            .iter()
            .map(|f| (f.path.clone(), crate::sync::content_hash(&f.content)))
            .collect();
        work.file_writes.push(super::FileWrite {
            target: target.to_string(),
            path: dir.to_path_buf(),
            item: format!("skill {}", skill.name),
            hash: Some(crate::sync::files_hash(&files)),
            files,
        });
    }
    Ok(())
}

/// Insert, replace or (with `None`) remove a managed block in a shared file.
pub fn upsert_block_file(
    work: &mut Work,
    path: &Path,
    id: &str,
    content: Option<&str>,
    overwrite: bool,
    target: &str,
) -> Result<()> {
    let cur = work.fs.read(path)?;
    if content.is_none() && cur.is_none() {
        return Ok(());
    }
    if let (Some(text), Some(c)) = (cur.as_deref(), content)
        && block::holds_original_of(text, id, c)
    {
        work.info(
            target,
            format!(
                "kept kitbag block '{id}' in {}: the profile holds a redacted copy of it",
                path.display()
            ),
        );
        return Ok(());
    }
    let next = block::upsert(cur.as_deref(), id, content);
    if Some(next.as_str()) != cur.as_deref() {
        let has_block = cur
            .as_deref()
            .is_some_and(|t| block::split(t).blocks.iter().any(|(b, _)| b == id));
        if has_block && content.is_some() && !overwrite {
            work.warn(
                target,
                format!(
                    "kept existing kitbag block '{id}' in {} because --no-overwrite was given",
                    path.display()
                ),
            );
            return Ok(());
        }
        if let Some(c) = content.filter(|c| has_redaction_marker(c)) {
            let _ = check_redacted(work, path, None, c.as_bytes(), target);
        }
        work.fs.write(path, next)?;
    }
    Ok(())
}

/// Write instructions (and optionally folded rules) into a shared markdown file.
pub fn write_instructions(
    work: &mut Work,
    path: &Path,
    profile: &Profile,
    opts: &ApplyOptions,
    fold_rules: bool,
    target: &str,
) -> Result<()> {
    let outside = work
        .fs
        .read(path)?
        .map(|t| block::split(&t).outside)
        .unwrap_or_default();
    let content = profile
        .instructions
        .as_deref()
        .map(|i| block::without_paragraphs_in(i, &outside))
        .filter(|c| !c.trim().is_empty());
    work.track(target, path, Some(&opts.block_id), "instructions".into());
    if !held(work, opts, path, Some(&opts.block_id)) {
        upsert_block_file(
            work,
            path,
            &opts.block_id,
            content.as_deref(),
            opts.overwrite,
            target,
        )?;
    }
    if fold_rules {
        let folded = block::fold_rules(&profile.rules);
        let id = format!("{}{RULES_BLOCK_SUFFIX}", opts.block_id);
        work.track(target, path, Some(&id), "rules".into());
        if !held(work, opts, path, Some(&id)) {
            upsert_block_file(work, path, &id, folded.as_deref(), opts.overwrite, target)?;
        }
    }
    Ok(())
}

/// Is this managed item one to leave as it is in the tool ([`ApplyOptions::hold`])?
pub fn held(work: &Work, opts: &ApplyOptions, path: &Path, block: Option<&str>) -> bool {
    if opts.hold.is_empty() {
        return false;
    }
    let real = work
        .fs
        .real_path(path)
        .unwrap_or_else(|_| path.to_path_buf());
    opts.hold.contains(&(real, block.map(str::to_string)))
}

/// Write one rule file kitbag owns, tracked for drift detection.
pub fn write_rule(
    work: &mut Work,
    path: &Path,
    content: &[u8],
    opts: &ApplyOptions,
    target: &str,
    name: &str,
) -> Result<()> {
    work.track(target, path, None, format!("rule {name}"));
    if held(work, opts, path, None) {
        return Ok(());
    }
    if write_owned(work, path, content, opts, target, &format!("rule '{name}'"))? {
        record_file(work, target, path, format!("rule {name}"), content);
    }
    Ok(())
}

/// Copy of `s` with every string rendered in `style`.
pub fn render_server(s: &McpServer, style: RefStyle, env: &Env, work: &mut Work) -> McpServer {
    s.map_strings(|v| render_refs(v, style, &env.vars, &mut work.render))
}

/// Resolves `${VAR}` references for tools that cannot expand them, and reports precisely.
pub struct Resolver<'a> {
    env: &'a Env,
    mode: SecretsMode,
    resolved: Vec<String>,
    /// Locations written with a value from the secrets bundle.
    bundled: Vec<String>,
    /// Locations written with a `${VAR:-fallback}` because VAR was unset.
    defaulted: Vec<String>,
    missing: Vec<String>,
    kept: Vec<String>,
}

impl<'a> Resolver<'a> {
    pub fn new(env: &'a Env, opts: &ApplyOptions) -> Self {
        Resolver {
            env,
            mode: opts.secrets,
            resolved: Vec::new(),
            bundled: Vec::new(),
            defaulted: Vec::new(),
            missing: Vec::new(),
            kept: Vec::new(),
        }
    }

    pub fn value(&mut self, v: &str, location: &str, work: &mut Work) -> String {
        if !has_ref(v) {
            return v.to_string();
        }
        if self.mode == SecretsMode::Never {
            self.kept.push(location.to_string());
            work.render.kept.extend(crate::secrets::refs_in(v));
            return v.to_string();
        }
        let mut probe = crate::secrets::RenderState::default();
        let names = crate::secrets::refs_in(v);
        // A value the secrets bundle holds comes before the environment's.
        let bundled: Vec<&String> = names
            .iter()
            .filter(|r| self.env.bundle.contains_key(*r))
            .collect();
        let out = if bundled.is_empty() {
            render_refs(v, RefStyle::Resolve, &self.env.vars, &mut probe)
        } else {
            // Only the names `v` uses, zeroed again once it is rendered.
            let mut vars: HashMap<String, String> = names
                .iter()
                .filter_map(|n| {
                    let value = match self.env.bundle.get(n) {
                        Some(s) => s.expose().to_string(),
                        None => self.env.vars.get(n)?.clone(),
                    };
                    Some((n.clone(), value))
                })
                .collect();
            let out = render_refs(v, RefStyle::Resolve, &vars, &mut probe);
            for value in vars.values_mut() {
                zeroize::Zeroize::zeroize(value);
            }
            out
        };
        work.render.resolved.extend(probe.resolved);
        work.render.missing.extend(probe.missing.iter().cloned());
        let from_env = names
            .iter()
            .any(|r| !self.env.bundle.contains_key(r) && self.env.vars.contains_key(r));
        if !probe.missing.is_empty() {
            self.missing.push(location.to_string());
        } else {
            if !bundled.is_empty() {
                self.bundled.push(location.to_string());
            }
            if from_env {
                self.resolved.push(location.to_string());
            }
        }
        if !probe.fallbacks.is_empty() {
            self.defaulted.push(location.to_string());
        }
        work.render.fallbacks.extend(probe.fallbacks);
        out
    }

    pub fn finish(self, work: &mut Work, target: &str, tool: &str, server: &str, file: &str) {
        if !self.resolved.is_empty() {
            work.warn(
                target,
                format!(
                    "MCP server '{server}': {} resolved from your environment and written to {file} ({tool} can't expand env references there)",
                    self.resolved.join(", ")
                ),
            );
        }
        if !self.bundled.is_empty() {
            work.warn(
                target,
                format!(
                    "MCP server '{server}': {} resolved from the secrets bundle and written to {file} ({tool} can't expand env references there)",
                    self.bundled.join(", ")
                ),
            );
        }
        if !self.defaulted.is_empty() {
            work.warn(
                target,
                format!(
                    "MCP server '{server}': {} written to {file} with the ${{VAR:-…}} fallback, because the variable is unset ({tool} can't expand env references there)",
                    self.defaulted.join(", ")
                ),
            );
        }
        if !self.missing.is_empty() {
            work.warn(
                target,
                format!(
                    "MCP server '{server}': {} reference unset env vars; written as placeholders. Set them and re-apply",
                    self.missing.join(", ")
                ),
            );
        }
        if !self.kept.is_empty() {
            work.warn(
                target,
                format!(
                    "MCP server '{server}': {} left as ${{VAR}} placeholders (secrets not resolved); {tool} won't expand them",
                    self.kept.join(", ")
                ),
            );
        }
    }
}

/// What a server entry runs or connects to: its `command`, or its URL
/// (`url`, Gemini CLI's `httpUrl` or Antigravity's `serverUrl`).
fn server_identity(def: &Map<String, Value>) -> (Option<&Value>, Option<&Value>) {
    (
        def.get("command"),
        def.get("url")
            .or_else(|| def.get("httpUrl"))
            .or_else(|| def.get("serverUrl")),
    )
}

/// Do two server entries run the same thing? Same command (or URL) and the
/// same args, so `npx -y good-pkg` and `npx -y evil-pkg` differ. Env
/// references in args (`${A}`, `${env:A}`, `$A`) don't count: `--key=${A}`
/// matches `--key=${B}`, and an arg that is only a reference matches anything
/// (it may have been resolved).
pub(crate) fn same_server(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    use std::sync::LazyLock;
    static REF: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\$\{[^}]*\}|\$[A-Za-z_][A-Za-z0-9_]*").expect("valid regex")
    });
    let args = |d: &Map<String, Value>| -> Vec<Value> {
        match d.get("args") {
            Some(Value::Array(a)) => a.clone(),
            Some(v) => vec![v.clone()],
            None => Vec::new(),
        }
    };
    let same_arg = |x: &Value, y: &Value| match (x, y) {
        (Value::String(x), Value::String(y)) => {
            let norm = |v: &str| REF.replace_all(v, regex::NoExpand("${}")).into_owned();
            let (x, y) = (norm(x), norm(y));
            x == y || x == "${}" || y == "${}"
        }
        _ => x == y,
    };
    let (aa, ba) = (args(a), args(b));
    server_identity(a) == server_identity(b)
        && aa.len() == ba.len()
        && aa.iter().zip(&ba).all(|(x, y)| same_arg(x, y))
}

/// The result of [`merge_server_def`].
#[derive(Debug, Clone, PartialEq)]
pub struct MergedServer {
    pub def: Map<String, Value>,
    /// Keys of the existing entry that were not carried over, because the
    /// server now runs a different command or args, or connects to a different URL.
    pub dropped: Vec<String>,
    /// OAuth settings the profile wanted that were not written, because the
    /// entry now connects to a different URL than the one that was there.
    pub refused: Vec<String>,
}

/// Combine an existing server definition with the one kitbag wants: keys kitbag
/// manages come from `want`; anything else the user set (timeouts, trust flags,
/// tool filters...) is preserved, as long as the entry still runs the same
/// command with the same args (see `same_server`) or connects to the same
/// URL. If it doesn't, it is a different server,
/// and keys such as `trust`, `headersHelper` or `oauth` granted to the old one
/// must not carry over: the entry is replaced wholesale. Returns `None` when
/// nothing would change.
pub fn merge_server_def(
    existing: Option<&Map<String, Value>>,
    want: &Map<String, Value>,
    managed: &[&str],
) -> Option<MergedServer> {
    let Some(cur) = existing else {
        return Some(MergedServer {
            def: want.clone(),
            dropped: Vec::new(),
            refused: Vec::new(),
        });
    };
    let extra = cur.iter().filter(|(k, _)| !managed.contains(&k.as_str()));
    let mut dropped = Vec::new();
    let mut refused = Vec::new();
    let same_url = same_server(cur, want);
    let mut out: Map<String, Value> = if same_url {
        extra.map(|(k, v)| (k.clone(), v.clone())).collect()
    } else {
        dropped = extra.map(|(k, _)| k.clone()).collect();
        Map::new()
    };
    for (k, v) in want {
        let oauth = crate::oauth::KEYS.contains(&k.as_str());
        // OAuth configuration belongs to one server: it is not written onto an
        // entry that now connects somewhere else (`oauth: false` only says the
        // server doesn't use it, so that one is).
        if oauth && !same_url && *v != Value::Bool(false) {
            refused.push(k.clone());
            continue;
        }
        match (out.get_mut(k), v) {
            // Keep what the user set inside the tool's own OAuth table
            // (`audiences`, a registered redirect...) next to what we write.
            (Some(Value::Object(have)), Value::Object(add)) if oauth => {
                for (ik, iv) in add {
                    have.insert(ik.clone(), iv.clone());
                }
            }
            _ => {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    let same = out.len() == cur.len() && out.iter().all(|(k, v)| cur.get(k) == Some(v));
    (!same).then_some(MergedServer {
        def: out,
        dropped,
        refused,
    })
}

/// [`crate::tool_filter::fold`], for an entry that is still the same server.
pub fn fold_filters(
    target: &str,
    cur: Option<&Map<String, Value>>,
    want: &mut Map<String, Value>,
) -> Vec<String> {
    match cur {
        Some(cur) if same_server(cur, want) => crate::tool_filter::fold(target, cur, want),
        _ => Vec::new(),
    }
}

pub fn note_filters(work: &mut Work, target: &str, name: &str, said: Vec<String>) {
    for what in said {
        work.warn(target, format!("MCP server '{name}': tool filter {what}"));
    }
}

/// Note the keys a replaced server entry lost.
pub fn note_dropped_server_keys(
    work: &mut Work,
    target: &str,
    name: &str,
    path: &Path,
    dropped: &[String],
) {
    if !dropped.is_empty() {
        work.warn(
            target,
            format!(
                "MCP server '{name}' in {} now runs a different command, arguments or URL, so settings of the old entry were not kept: {}",
                path.display(),
                dropped.join(", ")
            ),
        );
    }
}

/// Add `original`'s OAuth configuration to `def`, in `target`'s own keys.
/// `rendered` is the same server with its references in the tool's style.
/// Says what was left out, and why, in notes. A client secret is written only
/// where the tool documents a place for it in the entry and only as the
/// reference it is in the profile, never as a value.
pub fn add_oauth(
    work: &mut Work,
    target: &str,
    name: &str,
    (original, rendered): (&McpServer, &McpServer),
    def: &mut Map<String, Value>,
) {
    let (Some(o), Some(r)) = (&original.oauth, &rendered.oauth) else {
        return;
    };
    let w = crate::oauth::write(target, r, crate::oauth::secret_is_ref(o));
    for (k, v) in w.keys {
        def.insert(k, v);
    }
    if !w.unsupported.is_empty() {
        work.info(
            target,
            format!(
                "MCP server '{name}': no documented {target} key for OAuth setting(s) {}; not written",
                w.unsupported.join(", ")
            ),
        );
    }
    if w.secret_not_written && o.client_secret.is_some() {
        let why = match target {
            "claude-code" => {
                "Claude Code keeps it in the system keychain or a credentials file, not in the config"
            }
            "codex" => {
                "Codex stores it in config.toml as plain text and documents no env reference there"
            }
            _ if !crate::oauth::secret_is_ref(o) => "it is not an env reference",
            _ => "its docs name no place for it in the entry",
        };
        work.warn(
            target,
            format!(
                "MCP server '{name}': the OAuth client secret was not written to {target} ({why}); set it up in the tool"
            ),
        );
    }
}

/// Note OAuth settings that were not written because the server's URL changed.
pub fn note_refused_oauth(
    work: &mut Work,
    target: &str,
    name: &str,
    path: &Path,
    refused: &[String],
) {
    if !refused.is_empty() {
        work.warn(
            target,
            format!(
                "MCP server '{name}' in {} now connects to a different URL, so the profile's OAuth settings were not written onto it (an OAuth client belongs to one server); sign in again, or remove the entry and apply once more",
                path.display()
            ),
        );
    }
}

/// Merge server definitions into the object at `key_path` of a JSON file,
/// leaving every other key, and other servers, untouched.
pub fn merge_json_servers(
    work: &mut Work,
    path: &Path,
    key_path: &[&str],
    servers: &[(String, Value)],
    managed: &[&str],
    opts: &ApplyOptions,
    target: &str,
) -> Result<()> {
    merge_json_servers_off(work, (path, key_path), servers, managed, opts, target, None)
}

/// `disabled: true`, the flag Cline, Roo Code, Antigravity and opencode 2 use.
pub fn set_disabled_true(def: &mut Map<String, Value>) {
    def.insert("disabled".into(), json!(true));
}

/// `enabled: false`, the flag Zed, Hermes Agent and opencode 1 use.
pub fn set_enabled_false(def: &mut Map<String, Value>) {
    def.insert("enabled".into(), json!(false));
}

/// A tool's flag for a server it keeps off: how to set it on an entry, and
/// how to spell it in notes.
pub type OffFlag<'a> = (SetOff<'a>, &'a str);

/// [`merge_json_servers`] for a tool that has a flag for a server that is
/// off (`off`): a server the profile disables for the tool is turned off
/// with it, where kitbag added the entry and nobody edited it, instead of
/// being removed (see [`off_skipped_server`]). Without `off` it is removed.
pub fn merge_json_servers_off(
    work: &mut Work,
    (path, key_path): (&Path, &[&str]),
    servers: &[(String, Value)],
    managed: &[&str],
    opts: &ApplyOptions,
    target: &str,
    off: Option<OffFlag>,
) -> Result<()> {
    let skipped = skipped_servers(work, target);
    if servers.is_empty() && skipped.is_empty() {
        return Ok(());
    }
    let text = work.fs.read(path)?;
    if servers.is_empty() && text.is_none() {
        return Ok(());
    }
    let mut doc = JsonDoc::parse(text.as_deref(), path)?;
    let names: Vec<&str> = servers.iter().map(|(n, _)| n.as_str()).collect();
    doc.check_unique_keys(key_path, &names)?;
    let existing = doc.object(key_path);
    let mut changed = false;
    for name in &skipped {
        let mut full: Vec<&str> = key_path.to_vec();
        full.push(name);
        if let Some(off) = off {
            let cur = existing.get(name);
            if let Some(def) = off_skipped_server(work, opts, target, path, name, cur, off) {
                doc.set(&full, &def);
                changed = true;
            }
        } else if remove_skipped_server(work, opts, target, path, name, existing.get(name)) {
            doc.remove(&full);
            changed = true;
        }
    }
    for (name, def) in servers {
        let Value::Object(want) = def else { continue };
        let cur = existing.get(name).and_then(Value::as_object);
        let mut want = want.clone();
        let said = fold_filters(target, cur, &mut want);
        let Some(merged) = merge_server_def(cur, &want, managed) else {
            continue;
        };
        if cur.is_some() && !opts.overwrite {
            work.warn(
                target,
                format!(
                    "kept existing MCP server '{name}' in {} because --no-overwrite was given",
                    path.display()
                ),
            );
            continue;
        }
        note_filters(work, target, name, said);
        note_dropped_server_keys(work, target, name, path, &merged.dropped);
        note_refused_oauth(work, target, name, path, &merged.refused);
        let mut full: Vec<&str> = key_path.to_vec();
        full.push(name);
        let def = Value::Object(merged.def);
        doc.set(&full, &def);
        work.changed_servers
            .push((target.to_string(), name.clone()));
        record_server_write(work, target, path, name, Some(&def));
        changed = true;
    }
    if changed {
        work.fs.write(path, doc.render())?;
    }
    Ok(())
}

/// Deep merge: objects merge, arrays union, scalars from `b` win.
pub fn merge_settings(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            let mut out = x.clone();
            for v in y {
                if !out.contains(v) {
                    out.push(v.clone());
                }
            }
            Value::Array(out)
        }
        (Value::Object(x), Value::Object(y)) => {
            let mut out = x.clone();
            for (k, v) in y {
                let merged = match x.get(k) {
                    Some(cur) => merge_settings(cur, v),
                    None => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        (_, b) => b.clone(),
    }
}

/// Like [`merge_settings`], but existing scalar values win at every depth.
/// Sets `kept` when a differing value was kept.
pub fn merge_settings_keep(a: &Value, b: &Value, kept: &mut bool) -> Value {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut out = x.clone();
            for (k, v) in y {
                let merged = match x.get(k) {
                    Some(cur) => merge_settings_keep(cur, v, kept),
                    None => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        (Value::Array(_), Value::Array(_)) => merge_settings(a, b),
        (a, b) => {
            if a != b {
                *kept = true;
            }
            a.clone()
        }
    }
}

/// Merge allow-listed settings into the top level of a JSON settings file.
pub fn merge_json_settings(
    work: &mut Work,
    path: &Path,
    settings: &Map<String, Value>,
    opts: &ApplyOptions,
    target: &str,
) -> Result<()> {
    if settings.is_empty() {
        return Ok(());
    }
    let text = work.fs.read(path)?;
    let mut doc = JsonDoc::parse(text.as_deref(), path)?;
    let keys: Vec<&str> = settings.keys().map(String::as_str).collect();
    doc.check_unique_keys(&[], &keys)?;
    let current = doc.value();
    let mut changed = false;
    for (k, v) in settings {
        let cur = current.get(k);
        let next = match cur {
            None => v.clone(),
            Some(c) if opts.overwrite => merge_settings(c, v),
            Some(c) => {
                let mut kept = false;
                let merged = merge_settings_keep(c, v, &mut kept);
                if kept {
                    work.warn(
                        target,
                        format!("kept existing value(s) of setting '{k}' in {} because --no-overwrite was given", path.display()),
                    );
                }
                merged
            }
        };
        if cur == Some(&next) {
            continue;
        }
        doc.set(&[k], &next);
        changed = true;
    }
    if changed {
        work.fs.write(path, doc.render())?;
    }
    Ok(())
}

/// The profile's settings for `target`, restricted to the allow-list (dropped keys are noted).
pub fn safe_settings(profile: &Profile, target: &str, work: &mut Work) -> Map<String, Value> {
    let (allowed, dropped) = policy::filter(target, profile.settings.get(target));
    if !dropped.is_empty() {
        work.warn(
            target,
            format!(
                "settings not applied (not on kitbag's allow-list of safe keys): {}",
                dropped.join(", ")
            ),
        );
    }
    allowed
}

/// Take out of `settings` every list entry and value that carries a
/// `[REDACTED]` marker (capture removed a secret from it, so it no longer
/// means what it did), and say which were left out.
pub fn drop_redacted_settings(settings: &mut Map<String, Value>, target: &str, work: &mut Work) {
    fn marked(v: &Value) -> bool {
        match v {
            Value::String(s) => crate::secrets::has_redaction_marker(s),
            Value::Array(a) => a.iter().any(marked),
            Value::Object(o) => o.values().any(marked),
            _ => false,
        }
    }
    fn walk(v: &mut Value, path: &str, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => a.retain(|e| {
                let bad = marked(e);
                if bad {
                    out.push(format!("{path} {e}"));
                }
                !bad
            }),
            Value::Object(o) => {
                let bad: Vec<String> = o
                    .iter()
                    .filter(|(_, c)| matches!(c, Value::String(_)) && marked(c))
                    .map(|(k, _)| k.clone())
                    .collect();
                for k in bad {
                    o.remove(&k);
                    out.push(format!("{path}.{k}"));
                }
                for (k, c) in o.iter_mut() {
                    walk(c, &format!("{path}.{k}"), out);
                }
            }
            _ => {}
        }
    }
    let mut dropped = Vec::new();
    let keys: Vec<String> = settings.keys().cloned().collect();
    for k in keys {
        if let Some(Value::String(_)) = settings.get(&k)
            && settings.get(&k).is_some_and(marked)
        {
            settings.remove(&k);
            dropped.push(k);
        } else if let Some(v) = settings.get_mut(&k) {
            walk(v, &k, &mut dropped);
        }
    }
    if !dropped.is_empty() {
        settings.retain(|_, v| match v {
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            _ => true,
        });
        work.warn(
            target,
            format!(
                "settings with [REDACTED] markers not applied (capture removed a secret from them; add them back by hand): {}",
                dropped.join(", ")
            ),
        );
    }
}

/// Names of the profile's servers that [`servers_for`] left out for `target`.
pub fn skipped_servers(work: &Work, target: &str) -> Vec<String> {
    work.skipped_servers
        .iter()
        .filter(|(t, _)| t == target)
        .map(|(_, n)| n.clone())
        .collect()
}

/// [`skipped_servers`], taken out of the plan's list so the generic merge
/// leaves them alone: for a tool whose servers are switched off by a list
/// (see [`sync_off_list`]), not by removing the entry.
pub fn take_skipped_servers(work: &mut Work, target: &str) -> Vec<String> {
    let names = skipped_servers(work, target);
    work.skipped_servers.retain(|(t, _)| t != target);
    names
}

/// Mark the captured servers that the array at `key` of the JSON file `path`
/// names (a tool's own list of servers it keeps off) as disabled.
pub fn mark_disabled_from_list(
    cap: &mut Captured,
    path: &Path,
    key: &[&str],
    target: &str,
) -> Result<()> {
    let Some(text) = cap.read_config(path, target)? else {
        return Ok(());
    };
    let doc = JsonDoc::parse(Some(&text), path)?;
    let names = string_list(doc.get(key).as_ref());
    if names.is_empty() {
        return Ok(());
    }
    cap.sources.push(path.to_path_buf());
    for n in names {
        if let Some(s) = cap.profile.mcp_servers.get_mut(&n) {
            s.disabled = true;
        }
    }
    Ok(())
}

/// Note that the plan writes server `name` to `path` as `def`, or removes it (`None`).
pub fn record_server_write(
    work: &mut Work,
    target: &str,
    path: &Path,
    name: &str,
    def: Option<&Value>,
) {
    work.server_writes.push(super::ServerWrite {
        target: target.to_string(),
        path: path.to_path_buf(),
        name: name.to_string(),
        hash: def.map(crate::sync::entry_hash),
        off: false,
    });
    if def.is_none() {
        work.removed_servers
            .push((target.to_string(), name.to_string()));
    }
}

/// Why server `name`, which the profile disables for `target`, must stay as
/// it is in `path`, where its entry is `current`: `None` when kitbag may
/// change it. Only an entry an earlier apply of the same profile (same name
/// and source) put there, unchanged since, is kitbag's to change; anything
/// else (added by hand, by another profile, or edited) stays, and the plan
/// says why.
fn skipped_keep_reason(
    work: &Work,
    opts: &ApplyOptions,
    target: &str,
    path: &Path,
    name: &str,
    current: &Value,
) -> Option<String> {
    let real = work
        .fs
        .real_path(path)
        .unwrap_or_else(|_| path.to_path_buf());
    let rec = opts
        .applied_servers
        .iter()
        .find(|r| r.target == target && r.path == real && r.name == name)
        .filter(|r| r.hash.is_some());
    let remote = opts.git_removals.is_some();
    let file = crate::ui::tildify(path, &work.home);
    let disabled = format!("MCP server '{name}' is disabled for {target} in the profile");
    match rec {
        None => Some(format!(
            "{disabled}, but kitbag has no record of adding it to {file}, so it was left in place; remove it by hand if you don't want it"
        )),
        Some(r) if r.profile != work.profile => Some(format!(
            "{disabled}, but profile '{}' added it to {file}, so it was left in place",
            r.profile
        )),
        Some(r) if r.source.is_none() && remote => Some(format!(
            "{disabled}, but kitbag's record of adding it to {file} doesn't say where the profile came from, and this one is from a git source, so it was left in place; remove it by hand if you don't want it"
        )),
        Some(r) if r.source.is_some() && r.source != opts.source => Some(format!(
            "{disabled}, but a profile '{}' from {} added it to {file}, so it was left in place",
            r.profile,
            r.source.as_deref().unwrap_or_default()
        )),
        Some(r) if r.hash.as_deref() != Some(crate::sync::entry_hash(current).as_str()) => {
            Some(format!(
                "{disabled}, but it was edited in {file} since kitbag added it, so it was left in place; remove it by hand if you don't want it"
            ))
        }
        Some(_) if !opts.overwrite => Some(format!(
            "kept MCP server '{name}' in {file}, disabled for {target} in the profile, because --no-overwrite was given"
        )),
        Some(_) => None,
    }
}

/// A profile from a git source needs the opt-in for changing servers; without
/// it the change is held back, warned about and listed in the plan. Returns
/// `true` when it is held back.
fn held_back_from_git(
    work: &mut Work,
    opts: &ApplyOptions,
    target: &str,
    path: &Path,
    name: &str,
    what: &str,
) -> bool {
    if opts.git_removals.as_ref().is_none_or(|a| a.allows(name)) {
        return false;
    }
    let file = crate::ui::tildify(path, &work.home);
    work.warn(
        target,
        format!(
            "MCP server '{name}' is disabled for {target} in the profile, but the profile comes from a git source, so it was not {what} in {file} (pass --allow-git-mcp {name} to do it)"
        ),
    );
    work.withheld_removals
        .push((target.to_string(), name.to_string()));
    true
}

/// Should server `name`, which the profile disables for `target`, be removed
/// from `path`, where its entry is `current`? Only if `skipped_keep_reason`
/// finds nothing against it. A profile from a git source also needs the
/// opt-in for changing servers; without it the removal is held back. A
/// removal is noted and recorded.
pub fn remove_skipped_server(
    work: &mut Work,
    opts: &ApplyOptions,
    target: &str,
    path: &Path,
    name: &str,
    current: Option<&Value>,
) -> bool {
    let Some(current) = current else {
        return false;
    };
    if let Some(msg) = skipped_keep_reason(work, opts, target, path, name, current) {
        work.warn(target, msg);
        return false;
    }
    if held_back_from_git(work, opts, target, path, name, "removed from") {
        return false;
    }
    let file = crate::ui::tildify(path, &work.home);
    work.info(
        target,
        format!(
            "MCP server '{name}' removed from {file}: disabled for {target} in the profile (kitbag added it there before)"
        ),
    );
    record_server_write(work, target, path, name, None);
    true
}

/// Sets the tool's own "off" flag on a server entry (`disabled: true`,
/// `enabled: false` ...).
pub type SetOff<'a> = &'a dyn Fn(&mut Map<String, Value>);

/// Server `name` is disabled for `target` in the profile, and the tool
/// switches a server off with a flag on its entry: instead of removing the
/// entry kitbag added, return it with the flag set (`flag` names it for the
/// note), for the caller to write. `None` when there is nothing to do: no
/// entry, one that is off already (nothing is said, a second apply is up to
/// date), or one kitbag may not change (see `skipped_keep_reason`). Turning
/// the flag off again is the normal apply of the server, since the flag is
/// one of the keys kitbag manages. The change is noted and recorded.
pub fn off_skipped_server(
    work: &mut Work,
    opts: &ApplyOptions,
    target: &str,
    path: &Path,
    name: &str,
    current: Option<&Value>,
    (set_off, flag): OffFlag,
) -> Option<Value> {
    let current = current?;
    let mut off = current.as_object()?.clone();
    set_off(&mut off);
    let off = Value::Object(off);
    if &off == current {
        return None;
    }
    if let Some(msg) = skipped_keep_reason(work, opts, target, path, name, current) {
        work.warn(target, msg);
        return None;
    }
    if held_back_from_git(work, opts, target, path, name, "turned off in") {
        return None;
    }
    let file = crate::ui::tildify(path, &work.home);
    work.info(
        target,
        format!(
            "MCP server '{name}' turned off in {file}: disabled for {target} in the profile (kitbag added it there before; the entry stays with {flag})"
        ),
    );
    record_server_write(work, target, path, name, Some(&off));
    work.turned_off_servers
        .push((target.to_string(), name.to_string()));
    Some(off)
}

/// Where a tool lists the servers it keeps off, by name.
pub struct OffList<'a> {
    pub path: &'a Path,
    /// The array of server names, e.g. `["disabledMcpjsonServers"]` or
    /// `["mcp", "excluded"]`.
    pub key: &'a [&'a str],
    /// Spells the list for notes.
    pub label: &'a str,
}

/// For a tool that switches a server off by listing its name (Claude Code's
/// `disabledMcpjsonServers`, Gemini CLI's `mcp.excluded`, Copilot CLI's
/// `disabledMcpServers`) rather than with a flag on the entry.
///
/// * A server the profile disables for `target`, whose entry (in `entries`
///   under `entries_key`) an earlier apply wrote and nobody edited, stays
///   where it is and its name goes into the list.
/// * A server the profile enables (`enabled`), whose name the list holds
///   because an earlier apply of this profile put it there (the record says
///   so), has the name taken out again.
///
/// Names the user listed themselves are never touched. Call after the
/// entries are merged, so the entries are the ones the plan leaves.
pub fn sync_off_list(
    work: &mut Work,
    opts: &ApplyOptions,
    target: &str,
    (entries, entries_key): (&Path, &[&str]),
    list: &OffList,
    skipped: &[String],
    enabled: &[String],
) -> Result<()> {
    if skipped.is_empty() && enabled.is_empty() {
        return Ok(());
    }
    let present = match work.fs.read(entries)? {
        Some(text) => JsonDoc::parse(Some(&text), entries)?.object(entries_key),
        None => Map::new(),
    };
    let list_text = work.fs.read(list.path)?;
    if list_text.is_none() && skipped.iter().all(|n| !present.contains_key(n)) {
        return Ok(());
    }
    let mut doc = JsonDoc::parse(list_text.as_deref(), list.path)?;
    let mut names = string_list(doc.get(list.key).as_ref());
    let original = names.clone();
    let real = work
        .fs
        .real_path(entries)
        .unwrap_or_else(|_| entries.to_path_buf());
    let list_file = crate::ui::tildify(list.path, &work.home);
    for name in skipped {
        let Some(cur) = present.get(name) else {
            continue;
        };
        if names.contains(name) {
            continue;
        }
        if let Some(msg) = skipped_keep_reason(work, opts, target, entries, name, cur) {
            work.warn(target, msg);
            continue;
        }
        if held_back_from_git(work, opts, target, entries, name, "turned off in") {
            continue;
        }
        names.push(name.clone());
        work.info(
            target,
            format!(
                "MCP server '{name}' turned off: disabled for {target} in the profile, so its name was added to {} in {list_file} (kitbag added the server before; its entry stays)",
                list.label
            ),
        );
        work.server_writes.push(super::ServerWrite {
            target: target.to_string(),
            path: entries.to_path_buf(),
            name: name.clone(),
            hash: Some(crate::sync::entry_hash(cur)),
            off: true,
        });
        work.turned_off_servers
            .push((target.to_string(), name.clone()));
    }
    for name in enabled {
        if !names.contains(name) {
            continue;
        }
        let Some(cur) = present.get(name) else {
            continue;
        };
        let Some(rec) = opts
            .applied_servers
            .iter()
            .find(|r| r.target == target && r.path == real && &r.name == name && r.off)
        else {
            continue;
        };
        if rec.profile != work.profile || rec.source != opts.source {
            work.warn(
                target,
                format!(
                    "MCP server '{name}' is enabled for {target} in the profile, but {} in {list_file} lists it and was put there by a profile '{}'{}, so it was left off",
                    list.label,
                    rec.profile,
                    rec.source
                        .as_ref()
                        .map(|s| format!(" from {s}"))
                        .unwrap_or_default()
                ),
            );
            continue;
        }
        if !opts.overwrite {
            work.warn(
                target,
                format!(
                    "kept MCP server '{name}' in {} in {list_file}, enabled for {target} in the profile, because --no-overwrite was given",
                    list.label
                ),
            );
            continue;
        }
        names.retain(|n| n != name);
        work.info(
            target,
            format!(
                "MCP server '{name}' turned on again: enabled for {target} in the profile, so its name was taken out of {} in {list_file}",
                list.label
            ),
        );
        // A change to review, like any server the plan switches on.
        work.changed_servers
            .push((target.to_string(), name.clone()));
        work.server_writes.push(super::ServerWrite {
            target: target.to_string(),
            path: entries.to_path_buf(),
            name: name.clone(),
            hash: Some(crate::sync::entry_hash(cur)),
            off: false,
        });
    }
    if names != original {
        if names.is_empty() {
            // Leave no empty `mcp: {}` behind.
            let mut key = list.key;
            while !key.is_empty() {
                if key.len() < list.key.len() && doc.get(key).is_some_and(|v| v != json!({})) {
                    break;
                }
                doc.remove(key);
                key = &key[..key.len() - 1];
            }
        } else {
            doc.set(list.key, &json!(names));
        }
        work.fs.write(list.path, doc.render())?;
    }
    Ok(())
}

/// For a config file that `target` shares with `sharer` (the project
/// `.mcp.json`: Claude Code and Copilot): a server the profile keeps off
/// `target` is not removed from the file while the profile still gives it to
/// `sharer` and `sharer` uses the file, because it is in this plan or kitbag
/// wrote the entry there for it before. Otherwise the two targets would undo
/// each other. Call after [`servers_for`] and before [`merge_json_servers`].
pub fn keep_shared_servers(
    work: &mut Work,
    profile: &Profile,
    opts: &ApplyOptions,
    target: &str,
    sharer: &str,
    sharer_name: &str,
    path: &Path,
) {
    let real = work
        .fs
        .real_path(path)
        .unwrap_or_else(|_| path.to_path_buf());
    let in_plan = work.targets.iter().any(|t| t == sharer);
    let keep: Vec<String> = skipped_servers(work, target)
        .into_iter()
        .filter(|name| {
            let Some(s) = profile.mcp_servers.get(name) else {
                return false;
            };
            let recorded = opts.applied_servers.iter().any(|r| {
                r.target == sharer && r.path == real && &r.name == name && r.hash.is_some()
            });
            s.applies_to(sharer) && !s.disabled && (in_plan || recorded)
        })
        .collect();
    if keep.is_empty() {
        return;
    }
    let file = crate::ui::tildify(path, &work.home);
    for name in &keep {
        work.info(
            target,
            format!(
                "MCP server '{name}' is kept off {target} in the profile, but {sharer_name} gets it from {file}, which {target} reads too, so it was left there"
            ),
        );
    }
    work.skipped_servers
        .retain(|(t, n)| !(t == target && keep.contains(n)));
}

/// Servers from the profile that apply to `target`, noting disabled ones the tool can't represent.
pub fn servers_for<'p>(
    profile: &'p Profile,
    target: &str,
    work: &mut Work,
    disabled_supported: bool,
) -> Vec<(&'p String, &'p McpServer)> {
    let mut out = Vec::new();
    for (name, s) in &profile.mcp_servers {
        if let Some(why) = s.skip_reason(target) {
            work.info(
                target,
                format!("MCP server '{name}' skipped on {target}: disabled in profile ({why})"),
            );
            work.skipped_servers
                .push((target.to_string(), name.clone()));
            continue;
        }
        if s.disabled && !disabled_supported {
            work.info(
                target,
                format!("MCP server '{name}' is disabled in the profile; not written"),
            );
            continue;
        }
        if crate::tool_filter::dialect(target).is_none() {
            crate::tool_filter::note_unsupported(work, target, name, s);
        }
        out.push((name, s));
    }
    out
}

// ---------------------------------------------------------------------------
// Capturing

pub fn str_of(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn scalar_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub fn string_list(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(scalar_string).collect(),
        _ => Vec::new(),
    }
}

pub fn string_map(v: Option<&Value>) -> BTreeMap<String, String> {
    match v {
        Some(Value::Object(m)) => m
            .iter()
            .filter_map(|(k, v)| scalar_string(v).map(|s| (k.clone(), s)))
            .collect(),
        _ => BTreeMap::new(),
    }
}

/// The common `{command, args, env, cwd, url, headers}` shape used by JSON configs.
pub fn server_from_json(def: &Map<String, Value>) -> McpServer {
    McpServer {
        command: str_of(def.get("command")),
        args: string_list(def.get("args")),
        env: string_map(def.get("env")),
        cwd: str_of(def.get("cwd")),
        url: str_of(def.get("url")),
        headers: string_map(def.get("headers")),
        ..Default::default()
    }
}

/// The server definitions under `key` in a config file, warning about anything
/// malformed (`"mcpServers": []`, `"a": "not an object"`) instead of ignoring it.
pub fn server_entries<'v>(
    cap: &mut Captured,
    target: &str,
    file: &Path,
    key: &str,
    servers: Option<&'v Value>,
) -> Vec<(&'v String, &'v Map<String, Value>)> {
    let map = match servers {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Object(m)) => m,
        Some(other) => {
            cap.warn(
                target,
                format!(
                    "ignored '{key}' in {}: expected an object of servers, found {}",
                    file.display(),
                    json_kind(other)
                ),
            );
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (name, def) in map {
        match def {
            Value::Object(d) => out.push((name, d)),
            other => cap.warn(
                target,
                format!(
                    "skipped MCP server '{name}' in {}: expected an object, found {}",
                    file.display(),
                    json_kind(other)
                ),
            ),
        }
    }
    out
}

fn json_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// Normalise one captured server (tool syntax -> canonical), redact secrets, and add it.
pub fn import_server(
    cap: &mut Captured,
    target: &str,
    name: &str,
    server: McpServer,
    bare_dollar: bool,
) {
    if !is_valid_name(name) {
        cap.warn(
            target,
            format!("skipped MCP server '{name}': unsupported name"),
        );
        return;
    }
    let mut s = server.map_strings(|v| normalize_refs(v, bare_dollar));
    if let Some((home, os)) = &cap.home {
        s = s.map_strings(|v| crate::portable::to_home_relative(v, home, *os));
    }
    if s.command.is_none() && s.url.is_none() {
        cap.warn(
            target,
            format!("skipped MCP server '{name}': no command or url"),
        );
        return;
    }
    if s.oauth.is_some() && s.url.is_none() {
        s.oauth = None;
    }
    // A client secret is a credential, not configuration: only an env
    // reference to it comes along. The value is never shown.
    // With `--include secrets` it is carried instead: redaction below turns it
    // into a `${VAR}` and the value goes to the encrypted bundle.
    let carries = cap.keep_secrets
        && s.oauth
            .as_ref()
            .and_then(|o| o.client_secret.as_deref())
            .is_some_and(|v| !v.trim().is_empty());
    if !carries && crate::oauth::drop_literal_secret(&mut s) {
        cap.warn(
            target,
            format!(
                "MCP server '{name}': its OAuth client_secret is a literal value and was left out of the profile (kitbag keeps credentials out of profiles; `capture --include secrets` carries it, encrypted, in secrets.age, see #9). Use an env reference such as ${{CLIENT_SECRET}} in the tool to have it carried"
            ),
        );
    }
    // An explicit transport is only needed when inference would get it wrong.
    if s.transport == Some(Transport::Http)
        || (s.transport == Some(Transport::Stdio) && s.url.is_none())
    {
        s.transport = None;
    }
    let (redacted, redactions) = crate::secrets::redact_server_keeping(name, &s, cap.keep_secrets);
    if cap.profile.mcp_servers.contains_key(name) {
        return;
    }
    let s = redacted;
    cap.redactions.extend(redactions);
    cap.profile.mcp_servers.insert(name.to_string(), s);
}

fn append_instructions(cap: &mut Captured, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    cap.profile.instructions = Some(match cap.profile.instructions.take() {
        Some(cur) if cur.contains(text) => cur,
        Some(cur) => format!("{cur}\n\n{text}"),
        None => text.to_string(),
    });
}

/// Add free text to the captured instructions after redaction.
pub fn add_instructions(cap: &mut Captured, target: &str, text: &str, from: &Path) {
    let (red, kinds) = redact_text(text);
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!("redacted {} from {}", kinds.join(", "), from.display()),
        );
    }
    append_instructions(cap, &red);
}

/// Read one text item (instructions, rule, command) for capture: UTF-8, or
/// UTF-16 with a byte-order mark. Files that are too large, can't be read or
/// can't be decoded are skipped with a warning instead of failing the capture.
pub fn read_text_item(cap: &mut Captured, path: &Path, target: &str) -> Option<String> {
    let skip = |cap: &mut Captured, why: String| {
        cap.warn(target, format!("skipped {}: {why}", path.display()));
        None
    };
    if cap.escapes(path, target) {
        return None;
    }
    match std::fs::metadata(path) {
        Ok(m) if m.len() > MAX_FILE_BYTES => {
            return skip(
                cap,
                format!(
                    "{} KiB is over the {} limit for profile files",
                    m.len() / 1024,
                    max_file_size()
                ),
            );
        }
        _ => {}
    }
    match read_opt(path) {
        Ok(None) => None,
        Ok(Some(bytes)) => match decode_text(bytes) {
            Ok(text) => Some(text),
            Err(_) => skip(
                cap,
                "not valid UTF-8 (or UTF-16 with a byte-order mark)".into(),
            ),
        },
        Err(e) => skip(cap, format!("{e:#}")),
    }
}

/// Say which files in a tool's rules directory `dir` capture did not read
/// (everything except `own`, the one file kitbag writes), so a user with rule
/// files of their own sees they were left behind. Silent when there are none.
pub fn note_unread_rule_files(
    cap: &mut Captured,
    target: &str,
    dir: &Path,
    own: Option<&Path>,
    home: &Path,
) {
    if cap.escapes(dir, target) {
        return;
    }
    let Ok(files) = crate::plan_fs::walk_files(dir, 200) else {
        return;
    };
    let others: Vec<String> = files
        .into_iter()
        .filter(|rel| own != Some(crate::plan_fs::join_rel(dir, rel).as_path()))
        .collect();
    if others.is_empty() {
        return;
    }
    cap.info(
        target,
        format!(
            "{} rule file(s) in {} were not captured (kitbag carries instructions in one file; per-file rules are not supported on this target yet): {}",
            others.len(),
            crate::ui::tildify(dir, home),
            others.join(", ")
        ),
    );
}

/// Read an instructions file: user content plus kitbag-managed blocks, with folded rules recovered.
pub fn capture_instructions(cap: &mut Captured, path: &Path, target: &str) -> Result<()> {
    capture_instructions_from(cap, path, target, false).map(|_| ())
}

/// Like `capture_instructions`, but reads only the kitbag-managed blocks and
/// leaves the text around them alone. For a file whose own content isn't
/// portable instructions (Hermes's `SOUL.md`, a persona). Returns whether the
/// file had content outside a managed block that was left out.
pub fn capture_managed_instructions(cap: &mut Captured, path: &Path, target: &str) -> Result<bool> {
    capture_instructions_from(cap, path, target, true)
}

fn capture_instructions_from(
    cap: &mut Captured,
    path: &Path,
    target: &str,
    managed_only: bool,
) -> Result<bool> {
    let Some(text) = read_text_item(cap, path, target) else {
        return Ok(false);
    };
    if text.trim().is_empty() {
        return Ok(false);
    }
    cap.sources.push(path.to_path_buf());
    let split = block::split(&text);
    let skipped = managed_only && !split.outside.is_empty();
    let mut pieces = Vec::new();
    if !managed_only && !split.outside.is_empty() {
        pieces.push(split.outside);
    }
    for (_, inner) in split.blocks {
        let (rest, rules) = block::unfold_rules(&inner);
        if !rest.is_empty() {
            pieces.push(rest);
        }
        for r in rules {
            add_rule(cap, r, target);
        }
    }
    let combined = pieces.join("\n\n");
    add_instructions(cap, target, &combined, path);
    Ok(skipped)
}

/// Redact an optional frontmatter string in place, collecting the kinds found.
fn redact_opt(v: &mut Option<String>, kinds: &mut Vec<&'static str>) {
    if let Some(s) = v {
        let (red, k) = redact_text(s);
        if !k.is_empty() {
            *s = red;
            kinds.extend(k);
        }
    }
}

pub fn add_rule(cap: &mut Captured, mut r: Rule, target: &str) {
    let (body, mut kinds) = redact_text(&r.body);
    redact_opt(&mut r.description, &mut kinds);
    kinds.dedup();
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!("redacted {} from rule '{}'", kinds.join(", "), r.name),
        );
    }
    r.body = body;
    if !cap.profile.rules.iter().any(|x| x.name == r.name) {
        cap.profile.rules.push(r);
    }
}

pub fn add_command(cap: &mut Captured, mut c: Command, target: &str) {
    let (body, mut kinds) = redact_text(&c.body);
    redact_opt(&mut c.description, &mut kinds);
    redact_opt(&mut c.argument_hint, &mut kinds);
    for v in c.extra.values_mut() {
        kinds.extend(crate::secrets::redact_json_strings(v));
    }
    kinds.dedup();
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!("redacted {} from command '{}'", kinds.join(", "), c.name),
        );
    }
    c.body = body;
    if !cap.profile.commands.iter().any(|x| x.name == c.name) {
        cap.profile.commands.push(c);
    }
}

/// Add a captured custom agent, redacting secrets; the first one of a name wins.
/// Returns whether it was added.
pub fn add_agent(cap: &mut Captured, mut a: Agent, target: &str) -> bool {
    if cap.profile.agents.iter().any(|x| x.name == a.name) {
        return false;
    }
    let (body, mut kinds) = redact_text(&a.body);
    redact_opt(&mut a.description, &mut kinds);
    for v in a.extra.values_mut() {
        kinds.extend(crate::secrets::redact_json_strings(v));
    }
    kinds.dedup();
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!("redacted {} from agent '{}'", kinds.join(", "), a.name),
        );
    }
    a.body = body;
    cap.profile.agents.push(a);
    true
}

/// Add a captured output style, redacting secrets; the first one of a name
/// wins. Returns whether it was added.
pub fn add_output_style(cap: &mut Captured, mut o: OutputStyle, target: &str) -> bool {
    if cap.profile.output_styles.iter().any(|x| x.name == o.name) {
        return false;
    }
    let (body, mut kinds) = redact_text(&o.body);
    redact_opt(&mut o.description, &mut kinds);
    for v in o.extra.values_mut() {
        kinds.extend(crate::secrets::redact_json_strings(v));
    }
    kinds.dedup();
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!(
                "redacted {} from output style '{}'",
                kinds.join(", "),
                o.name
            ),
        );
    }
    o.body = body;
    cap.profile.output_styles.push(o);
    true
}

/// One agent file found by [`agent_files`]: the profile name, the path, and
/// the file's text.
pub struct AgentFile {
    pub name: String,
    pub path: PathBuf,
    pub text: String,
}

/// The agent files directly in `dir`: `<name><ext>`, and with `nested`
/// (`Some("agent.md")`) also `<name>/<nested>`. Folders are not searched
/// further, since the tools that use this document only those places. A
/// README is skipped with a note, and so is a file name the profile can't
/// hold. Two files for one name are an error.
pub fn agent_files(
    cap: &mut Captured,
    dir: &Path,
    ext: &str,
    nested: Option<&str>,
    target: &str,
    what: &str,
) -> Result<Vec<AgentFile>> {
    let mut out = Vec::new();
    if cap.escapes(dir, target) {
        return Ok(out);
    }
    let mut seen = BTreeMap::new();
    for rel in walk_files(dir, 500)? {
        let name = match rel.split_once('/') {
            None => match rel.strip_suffix(ext) {
                Some(stem) if !stem.is_empty() => stem.to_string(),
                _ => continue,
            },
            Some((folder, rest)) if nested == Some(rest) => folder.to_string(),
            Some(_) => continue,
        };
        let path = join_rel(dir, &rel);
        if name.eq_ignore_ascii_case("readme") {
            cap.warn(
                target,
                format!("skipped {}: a README, not {what}", path.display()),
            );
            continue;
        }
        claim_name(&mut seen, dir, &rel, &name)?;
        if !is_valid_name(&name) {
            cap.warn(
                target,
                format!("skipped {}: unsupported file name", path.display()),
            );
            continue;
        }
        if let Some(text) = read_text_item(cap, &path, target) {
            out.push(AgentFile { name, path, text });
        }
    }
    Ok(out)
}

/// Capture the markdown agent files of `dir` (see [`agent_files`]).
pub fn capture_agent_dir(
    cap: &mut Captured,
    dir: &Path,
    nested: Option<&str>,
    target: &str,
    what: &str,
) -> Result<()> {
    for f in agent_files(cap, dir, ".md", nested, target, what)? {
        if add_agent(
            cap,
            crate::profile_io::agent_from_markdown(&f.name, &f.text),
            target,
        ) {
            cap.sources.push(f.path);
        }
    }
    Ok(())
}

/// How an agent file names its agent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentName {
    /// The file needs a `name`: the agent's own, else the profile name.
    Required,
    /// `name` is optional (the file name stands in): written only when the
    /// agent carries one.
    Optional,
}

/// An agent as a markdown file with only the frontmatter keys `keys` that
/// `accept` takes, and the keys left out. `name` is handled by `name`; it is
/// not subject to `keys`. Nothing is translated: values are written as they
/// are or the key is left out.
pub fn documented_agent(
    a: &Agent,
    name: AgentName,
    keys: &[&str],
    accept: impl Fn(&str, &Value) -> bool,
) -> (String, Vec<String>) {
    let mut entries: Vec<(&str, Value)> = Vec::new();
    match (a.extra.get("name"), name) {
        (Some(n), _) => entries.push(("name", n.clone())),
        (None, AgentName::Required) => entries.push(("name", json!(a.name))),
        (None, AgentName::Optional) => {}
    }
    entries.push(("description", frontmatter::opt(&a.description)));
    let mut dropped = Vec::new();
    for (k, v) in &a.extra {
        if k == "name" {
            continue;
        }
        if keys.contains(&k.as_str()) && accept(k, v) {
            entries.push((k.as_str(), v.clone()));
        } else {
            dropped.push(k.clone());
        }
    }
    (frontmatter::render(&entries, &a.body), dropped)
}

/// Say which keys an agent file leaves out, and that `model` and `tools`
/// are written as they are.
pub fn note_agent_keys(work: &mut Work, target: &str, tool: &str, a: &Agent, dropped: &[String]) {
    if !dropped.is_empty() {
        work.warn(
            target,
            format!(
                "agent '{}': {} left out of the agent file; {tool}'s documented agent format has no counterpart that kitbag could carry over (tool lists, permissions and models are not translated between tools)",
                a.name,
                dropped.join(", ")
            ),
        );
    }
    let carried: Vec<&str> = ["model", "tools"]
        .into_iter()
        .filter(|k| a.extra.contains_key(*k) && !dropped.iter().any(|d| d == k))
        .collect();
    if !carried.is_empty() {
        work.info(
            target,
            format!(
                "agent '{}': {} written as it is; kitbag does not translate model ids or tool names, so check {} against {tool}'s",
                a.name,
                carried.join(" and "),
                if carried.len() == 1 { "it" } else { "them" }
            ),
        );
    }
}

/// Remember which file a flattened name came from; two different files that
/// flatten to the same name (`team-build.md`, `team/build.md`) are an error
/// rather than one silently replacing the other.
pub fn claim_name(
    seen: &mut std::collections::BTreeMap<String, String>,
    dir: &Path,
    rel: &str,
    name: &str,
) -> Result<()> {
    if let Some(prev) = seen.insert(name.to_string(), rel.to_string())
        && prev != rel
    {
        bail!(
            "{} and {} both flatten to the name '{name}'; rename one of them",
            join_rel(dir, &prev).display(),
            join_rel(dir, rel).display()
        );
    }
    Ok(())
}

/// `frontend/component.md` -> `frontend-component`.
pub fn name_from_rel(rel: &str, ext: &str) -> String {
    rel.strip_suffix(ext)
        .unwrap_or(rel)
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MdKind {
    Rule,
    Command,
}

/// Capture `<dir>/**/*.<ext>` markdown files as rules or commands.
pub fn capture_markdown_dir(
    cap: &mut Captured,
    dir: &Path,
    ext: &str,
    kind: MdKind,
    target: &str,
) -> Result<()> {
    capture_md_files(
        cap,
        dir,
        ext,
        false,
        None,
        target,
        &mut |cap, name, text, path| {
            cap.sources.push(path.to_path_buf());
            match kind {
                MdKind::Rule => {
                    cap.rule_files.push((name.to_string(), path.to_path_buf()));
                    add_rule(cap, rule_from_markdown(name, text), target)
                }
                MdKind::Command => add_command(cap, command_from_markdown(name, text), target),
            }
        },
    )
}

/// Walk `<dir>/**/*.<ext>` (only the files directly in `dir` when `flat`),
/// read each one and hand `(name, text, path)` to `each`. `skip` is a file to
/// leave out (the one kitbag writes instructions to). Names come from the
/// relative path as for [`capture_markdown_dir`].
pub fn capture_md_files(
    cap: &mut Captured,
    dir: &Path,
    ext: &str,
    flat: bool,
    skip: Option<&Path>,
    target: &str,
    each: &mut dyn FnMut(&mut Captured, &str, &str, &Path),
) -> Result<()> {
    if cap.escapes(dir, target) {
        return Ok(());
    }
    let mut seen = std::collections::BTreeMap::new();
    for rel in walk_files(dir, 500)? {
        if !rel.ends_with(ext) || (flat && rel.contains('/')) {
            continue;
        }
        let path = join_rel(dir, &rel);
        if skip == Some(path.as_path()) {
            continue;
        }
        let Some(text) = read_text_item(cap, &path, target) else {
            continue;
        };
        let name = name_from_rel(&rel, ext);
        claim_name(&mut seen, dir, &rel, &name)?;
        if !is_valid_name(&name) {
            cap.warn(
                target,
                format!("skipped {}: unsupported file name", path.display()),
            );
            continue;
        }
        each(cap, &name, &text, &path);
    }
    Ok(())
}

/// Say which files under `dir` capture left behind: those for which `taken`
/// (given the `/`-separated path relative to `dir`) is false. `why` finishes
/// "were not captured (...)". Silent when there are none.
pub fn note_uncaptured(
    cap: &mut Captured,
    target: &str,
    dir: &Path,
    home: &Path,
    why: &str,
    taken: &dyn Fn(&str) -> bool,
) {
    if cap.escapes(dir, target) {
        return;
    }
    let Ok(files) = walk_files(dir, 200) else {
        return;
    };
    let left: Vec<String> = files.into_iter().filter(|rel| !taken(rel)).collect();
    if left.is_empty() {
        return;
    }
    cap.info(
        target,
        format!(
            "{} file(s) in {} were not captured ({why}): {}",
            left.len(),
            crate::ui::tildify(dir, home),
            left.join(", ")
        ),
    );
}

const APPLIES_PREFIX: &str = "_Applies when working with files matching: ";
const ON_DEMAND_LINE: &str = "_Use when relevant to the task._";

/// The first line of a rule file for a tool without file-scoped rules, saying
/// when the rule applies; none for an always-on rule.
pub fn rule_lead_line(r: &Rule) -> Option<String> {
    match r.mode() {
        RuleMode::Globs => Some(format!(
            "{APPLIES_PREFIX}{}_",
            r.globs
                .iter()
                .map(|g| format!("`{g}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        RuleMode::OnDemand => Some(ON_DEMAND_LINE.to_string()),
        RuleMode::Always => None,
    }
}

/// A rule file's text as a rule, reading back the line [`rule_lead_line`] wrote.
pub fn rule_from_lead_line(name: &str, text: &str) -> Rule {
    let mut r = rule_from_markdown(name, text);
    let body = r.body.clone();
    let first = body.lines().next().unwrap_or_default();
    let globs = first
        .strip_prefix(APPLIES_PREFIX)
        .and_then(|g| g.strip_suffix('_'))
        .and_then(|g| g.strip_prefix('`')?.strip_suffix('`'))
        .map(|g| g.split("`, `").map(str::to_string).collect::<Vec<_>>())
        .filter(|g| g.iter().all(|x| !x.is_empty() && !x.contains('`')));
    if let (Some(globs), true) = (globs, r.globs.is_empty()) {
        r.globs = globs;
        r.body = body[first.len()..].trim().to_string();
    } else if first == ON_DEMAND_LINE && r.globs.is_empty() && r.always_apply.is_none() {
        r.always_apply = Some(false);
        r.body = body[first.len()..].trim().to_string();
    }
    r
}

/// The directory of `dirs` that already has `file` (as planned), else the first.
/// For tools that read several layouts of one kind of file: a rule that is
/// already in the older layout is updated there instead of copied.
pub fn dir_holding(work: &Work, dirs: &[PathBuf], file: &str) -> Result<PathBuf> {
    for d in dirs {
        if work.fs.read_bytes(&d.join(file)).ok().flatten().is_some() {
            return Ok(d.clone());
        }
    }
    Ok(dirs[0].clone())
}

/// Tell the user when skill `name`, about to be written to `dirs[0]`, also
/// exists in another of the `dirs` the tool reads, where the tool may see two.
pub fn note_shadowed_skill(work: &mut Work, target: &str, dirs: &[PathBuf], name: &str) {
    for d in dirs.iter().skip(1) {
        if work
            .fs
            .read_bytes(&d.join(name).join("SKILL.md"))
            .ok()
            .flatten()
            .is_some()
        {
            let shown = crate::ui::tildify(&d.join(name), &work.home);
            work.info(
                target,
                format!("skill '{name}' also exists in {shown}, which is not kitbag's; the tool reads both folders and may see two copies"),
            );
        }
    }
}

/// A warning when a skill's `SKILL.md` names itself something other than its
/// directory, which Cline and Roo Code both require to match.
pub fn skill_name_mismatch(skill: &Skill) -> Option<String> {
    let text = String::from_utf8_lossy(&skill.main_file()?.content).into_owned();
    let doc = frontmatter::parse(&text);
    let name = frontmatter::string(doc.data.get("name"))?;
    (name != skill.name).then(|| {
        format!(
            "skill '{}': the name in its SKILL.md is '{name}', but the name must match the directory name, so the tool may not load it",
            skill.name
        )
    })
}

/// Capture every `<dir>/<name>/SKILL.md` skill with its supporting files.
pub fn capture_skills_dir(cap: &mut Captured, dir: &Path, target: &str) -> Result<()> {
    if cap.escapes(dir, target) {
        return Ok(());
    }
    for name in subdirs(dir)? {
        capture_skill(cap, dir, name, target)?;
    }
    Ok(())
}

/// Capture the skill `<dir>/<name>/SKILL.md` with its supporting files, if it
/// is one (a valid name, not already captured, not escaping the home).
pub fn capture_skill(cap: &mut Captured, dir: &Path, name: String, target: &str) -> Result<()> {
    if !is_valid_name(&name) || cap.profile.skills.iter().any(|s| s.name == name) {
        return Ok(());
    }
    let skill_dir = dir.join(&name);
    if cap.escapes(&skill_dir, target) {
        return Ok(());
    }
    let walk = match walk_confined(&skill_dir, MAX_SKILL_FILES) {
        Ok(w) => w,
        Err(e) => {
            cap.warn(target, format!("skipped skill '{name}': {e:#}"));
            return Ok(());
        }
    };
    if !walk.files.iter().any(|r| r == "SKILL.md") {
        return Ok(());
    }
    for why in &walk.skipped {
        cap.warn(target, format!("skipped skill file '{name}/{why}'"));
    }
    if walk.truncated {
        cap.warn(
                target,
                format!("skill '{name}' has more than {MAX_SKILL_FILES} files; only the first {MAX_SKILL_FILES} were captured"),
            );
    }
    let mut files = Vec::new();
    let mut broken = false;
    for rel in walk.files {
        let path = join_rel(&skill_dir, &rel);
        let skip = |cap: &mut Captured, why: String| {
            cap.warn(target, format!("skipped skill file '{name}/{rel}': {why}"));
        };
        match std::fs::metadata(&path) {
            Ok(m) if m.len() > MAX_FILE_BYTES => {
                skip(
                    cap,
                    format!(
                        "{} KiB is over the {} limit for profile files",
                        m.len() / 1024,
                        max_file_size()
                    ),
                );
                broken |= rel == "SKILL.md";
                continue;
            }
            _ => {}
        }
        let mut bytes = match read_opt(&path) {
            Ok(Some(b)) => b,
            Ok(None) => continue,
            Err(e) => {
                skip(cap, format!("{e:#}"));
                broken |= rel == "SKILL.md";
                continue;
            }
        };
        if rel == "SKILL.md" {
            match decode_text(bytes) {
                Ok(text) => bytes = text.into_bytes(),
                Err(_) => {
                    skip(
                        cap,
                        "not valid UTF-8 (or UTF-16 with a byte-order mark)".into(),
                    );
                    broken = true;
                    continue;
                }
            }
        }
        if let Some(why) = crate::secrets::sensitive_file(&rel, &bytes) {
            cap.warn(target, format!("skipped skill file '{name}/{rel}': {why}; keep it out of the profile and provide it locally"));
            continue;
        }
        let content = match String::from_utf8(bytes) {
            Ok(text) => {
                let (red, kinds) = crate::secrets::redact_support_file(&rel, &text);
                if !kinds.is_empty() {
                    cap.warn(
                        target,
                        format!("redacted {} from skill '{name}/{rel}'", kinds.join(", ")),
                    );
                }
                red.into_bytes()
            }
            Err(e) => e.into_bytes(),
        };
        files.push(SkillFile {
            path: rel,
            content,
            executable: skill_file_executable(&path),
        });
    }
    if broken {
        cap.warn(
            target,
            format!("skipped skill '{name}': its SKILL.md couldn't be captured"),
        );
        return Ok(());
    }
    cap.sources.push(skill_dir);
    cap.profile.skills.push(Skill {
        description: skill_description(&files),
        name,
        files,
        ..Default::default()
    });
    Ok(())
}

/// Allow-listed keys of a settings object, with notes about notable skipped keys.
pub fn pick_settings(cap: &mut Captured, target: &str, doc: &Map<String, Value>) {
    let keys = policy::allowed_keys(target);
    let mut picked: Map<String, Value> = doc
        .iter()
        .filter(|(k, v)| keys.contains(&k.as_str()) && !v.is_null())
        .map(|(k, v)| {
            (
                k.clone(),
                policy::restrict_nested(target, k, &strip_nulls(v)).0,
            )
        })
        .filter(|(k, v)| {
            // `agent` of Zed with only keys that are not carried (or a key of
            // opencode's `cli.json` with an unusable value): nothing to keep.
            !(v.as_object().is_some_and(serde_json::Map::is_empty)
                && !doc
                    .get(k)
                    .and_then(Value::as_object)
                    .is_some_and(serde_json::Map::is_empty))
        })
        .collect();
    if let Some((home, os)) = &cap.home {
        crate::portable::capture_settings(target, &mut picked, home, *os);
    }
    // Permission rules such as `Bash(curl -H 'X-Api-Key: ...' *)` can embed secrets.
    let mut kinds = Vec::new();
    for (k, v) in picked.iter_mut() {
        kinds.extend(crate::secrets::redact_json_strings(v));
        // Nested values under secret-sounding names (`ui.apiToken`), which
        // free text only catches when they mix letters and digits.
        if crate::secrets::redact_secret_fields(v, Some(k))
            && !kinds.contains(&"secret-named-field")
        {
            kinds.push("secret-named-field");
        }
    }
    kinds.dedup();
    if !kinds.is_empty() {
        cap.warn(
            target,
            format!("redacted {} from settings", kinds.join(", ")),
        );
    }
    if !picked.is_empty() {
        // opencode reads two files (`opencode.json`, `cli.json`) into one table.
        cap.profile
            .settings
            .entry(target.to_string())
            .or_default()
            .extend(picked);
    }
}

fn strip_nulls(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), strip_nulls(v)))
                .collect(),
        ),
        Value::Array(a) => {
            Value::Array(a.iter().filter(|v| !v.is_null()).map(strip_nulls).collect())
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_merge() {
        let a = json!({"permissions": {"allow": ["A"], "deny": ["X"]}, "model": "a"});
        let b = json!({"permissions": {"allow": ["A", "B"]}, "model": "b"});
        assert_eq!(
            merge_settings(&a, &b),
            json!({"permissions": {"allow": ["A", "B"], "deny": ["X"]}, "model": "b"})
        );
    }

    #[test]
    fn required_skill_frontmatter() {
        let s = Skill {
            name: "x".into(),
            description: None,
            files: vec![SkillFile {
                path: "SKILL.md".into(),
                content: b"---\nlicense: MIT\n---\nBody\n".to_vec(),
                executable: false,
            }],
            ..Default::default()
        };
        let out = skill_with_required_frontmatter(&s);
        let text = String::from_utf8(out.files[0].content.clone()).unwrap();
        assert_eq!(
            text,
            "---\nname: x\ndescription: x skill\nlicense: MIT\n---\n\nBody\n"
        );
    }

    #[test]
    fn rel_names() {
        assert_eq!(
            name_from_rel("frontend/component.md", ".md"),
            "frontend-component"
        );
        assert_eq!(name_from_rel("a b.mdc", ".mdc"), "a-b");
    }

    #[test]
    fn server_url_is_part_of_a_servers_identity() {
        let obj = |v: Value| v.as_object().unwrap().clone();
        let managed = &["serverUrl", "url", "headers"];
        // A different Antigravity serverUrl is a different server: its oauth goes.
        let cur = obj(json!({"serverUrl": "https://good.example/mcp", "oauth": {"clientId": "x"}}));
        let want = obj(json!({"serverUrl": "https://other.example/mcp"}));
        let m = merge_server_def(Some(&cur), &want, managed).unwrap();
        assert_eq!(m.dropped, vec!["oauth"]);
        assert_eq!(
            Value::Object(m.def),
            json!({"serverUrl": "https://other.example/mcp"})
        );
        // The same URL under the older `url` key is the same server.
        let cur = obj(json!({"url": "https://good.example/mcp", "timeoutSeconds": 30}));
        let want = obj(json!({"serverUrl": "https://good.example/mcp"}));
        let m = merge_server_def(Some(&cur), &want, managed).unwrap();
        assert!(m.dropped.is_empty());
        assert_eq!(
            Value::Object(m.def),
            json!({"timeoutSeconds": 30, "serverUrl": "https://good.example/mcp"})
        );
    }
}

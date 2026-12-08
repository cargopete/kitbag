//! Ignore files: one list of patterns in the profile, written to the ignore
//! file of each tool that has one (`.cursorignore`, `.geminiignore` ...).
//!
//! Opt-in twice over: `capture --include ignore` reads the files, and
//! `[ignore] enabled = true` in the manifest lets `apply` write them. Tools
//! without an ignore file get a warning. kitbag owns only the lines between
//! its `# kitbag:begin` / `# kitbag:end` markers; the rest of the file is kept.

use std::path::Path;

use anyhow::Result;

use crate::adapters::{Adapter, ApplyOptions, Captured, Env, Level, Note, Work};
use crate::engine::CaptureResult;
use crate::model::Ignore;

const NOTE: &str = "# Managed by kitbag. Edit the profile and re-apply instead of editing here.";

fn begin(id: &str) -> String {
    format!("# kitbag:begin {id}")
}
fn end(id: &str) -> String {
    format!("# kitbag:end {id}")
}

/// The patterns in an ignore file: its lines without blanks and comments.
pub fn patterns_in(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// `existing` with the managed block `id` holding `patterns`: replaced in
/// place, or appended when there is none.
pub fn upsert(existing: Option<&str>, id: &str, patterns: &[String]) -> String {
    let mut block = vec![begin(id), NOTE.to_string()];
    block.extend(patterns.iter().cloned());
    block.push(end(id));
    let block = block.join("\n");
    let Some(text) = existing.filter(|t| !t.trim().is_empty()) else {
        return format!("{block}\n");
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.trim() == begin(id));
    let stop = start.and_then(|s| {
        lines[s..]
            .iter()
            .position(|l| l.trim() == end(id))
            .map(|e| s + e)
    });
    match (start, stop) {
        (Some(s), Some(e)) => {
            let mut out: Vec<&str> = lines[..s].to_vec();
            out.push(&block);
            out.extend(&lines[e + 1..]);
            format!("{}\n", out.join("\n"))
        }
        _ => format!("{}\n\n{block}\n", text.trim_end_matches('\n')),
    }
}

/// Read every target's ignore file into the profile's list (union, in first-seen
/// order) and turn the list on: asking for `--include ignore` is the opt-in.
pub fn capture(targets: &[&dyn Adapter], env: &Env, out: &mut CaptureResult) {
    let mut cap = Captured::for_env(env);
    let mut patterns: Vec<String> = Vec::new();
    let mut found = false;
    for a in targets {
        let Some(path) = a.ignore_file(env) else {
            continue;
        };
        let Ok(Some(text)) = cap.read_config(&path, a.id()) else {
            continue;
        };
        found = true;
        out.sources.push(path.clone());
        for p in patterns_in(&text) {
            if !patterns.contains(&p) {
                patterns.push(p);
            }
        }
    }
    out.notes.extend(cap.notes);
    if found {
        out.profile.ignore = Some(Ignore {
            enabled: true,
            patterns,
        });
    }
}

/// Plan the ignore file of each applied target.
pub fn plan(
    profile: &Profile,
    applied: &[String],
    env: &Env,
    opts: &ApplyOptions,
    work: &mut Work,
) -> Result<()> {
    let Some(ig) = &profile.ignore else {
        return Ok(());
    };
    if !ig.enabled || ig.patterns.is_empty() {
        return Ok(());
    }
    for id in applied {
        let Some(a) = crate::adapters::get(id) else {
            continue;
        };
        let Some(path) = a.ignore_file(env) else {
            work.notes.push(Note {
                level: Level::Warn,
                target: id.clone(),
                message: format!(
                    "{} has no ignore file at {} scope kitbag knows of; ignore list skipped",
                    a.name(),
                    env.scope
                ),
            });
            continue;
        };
        write(&path, &opts.block_id, &ig.patterns, work)?;
    }
    Ok(())
}

fn write(path: &Path, id: &str, patterns: &[String], work: &mut Work) -> Result<()> {
    let existing = work.fs.read(path)?;
    work.fs
        .write(path, upsert(existing.as_deref(), id, patterns))
}

use crate::model::Profile;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_patterns_without_comments() {
        assert_eq!(patterns_in("# c\n\n.env\n dist/ \n"), [".env", "dist/"]);
    }

    #[test]
    fn upsert_keeps_the_rest_and_is_stable() {
        let p = vec![".env".to_string()];
        let once = upsert(Some("mine/\n"), "x", &p);
        assert!(once.starts_with("mine/\n\n# kitbag:begin x"));
        assert_eq!(upsert(Some(&once), "x", &p), once);
        let new = upsert(Some(&once), "x", &["a/".to_string()]);
        assert!(new.contains("a/") && !new.contains(".env") && new.starts_with("mine/\n"));
    }
}

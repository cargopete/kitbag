//! `kitbag doctor SOURCE --budget`: how much always-loaded text a profile puts
//! in front of each tool (#172).
//!
//! Counted per tool: the profile's instructions, and the name and description
//! of each rule and skill that applies to it. Bodies are not counted: a skill's
//! body and a rule's file contents are read on demand or by glob.

use serde_json::{Value, json};

use crate::adapters::{Adapter, Feature, Scope, Support};
use crate::mcp_tokens::CHARS_PER_TOKEN;
use crate::model::Profile;

/// One piece of always-loaded text.
pub struct Item {
    pub kind: &'static str,
    pub name: String,
    pub bytes: usize,
    pub tokens: usize,
}

impl Item {
    fn new(kind: &'static str, name: &str, text: &str) -> Self {
        Item {
            kind,
            name: name.to_string(),
            bytes: text.len(),
            tokens: text.chars().count().div_ceil(CHARS_PER_TOKEN),
        }
    }
}

/// What one tool loads.
pub struct ToolBudget {
    pub id: &'static str,
    pub name: &'static str,
    pub items: Vec<Item>,
}

impl ToolBudget {
    pub fn bytes(&self) -> usize {
        self.items.iter().map(|i| i.bytes).sum()
    }
    /// The sum of the items' estimates, so the breakdown adds up.
    pub fn tokens(&self) -> usize {
        self.items.iter().map(|i| i.tokens).sum()
    }
}

/// A rule or skill with no description, for the tools it applies to.
pub struct Finding {
    pub kind: &'static str,
    pub name: String,
    pub tools: Vec<&'static str>,
}

pub struct Report {
    pub tools: Vec<ToolBudget>,
    pub findings: Vec<Finding>,
}

/// The always-loaded text of `p` for each of `targets`.
pub fn measure(p: &Profile, targets: &[&dyn Adapter], scope: Scope) -> Report {
    let mut tools = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut flag = |kind: &'static str, name: &str, tool: &'static str| match findings
        .iter_mut()
        .find(|f| f.kind == kind && f.name == name)
    {
        Some(f) => f.tools.push(tool),
        None => findings.push(Finding {
            kind,
            name: name.to_string(),
            tools: vec![tool],
        }),
    };
    for a in targets {
        let has = |f| a.supports(scope, f) != Support::None;
        let mut items = Vec::new();
        if has(Feature::Instructions)
            && let Some(text) = &p.instructions
        {
            items.push(Item::new("instructions", "instructions", text));
        }
        if has(Feature::Rules) {
            for r in p.rules.iter().filter(|r| r.targeting.applies_to(a.id())) {
                match r.description.as_deref().filter(|d| !d.trim().is_empty()) {
                    Some(d) => items.push(Item::new("rule", &r.name, &format!("{}{d}", r.name))),
                    None => {
                        items.push(Item::new("rule", &r.name, &r.name));
                        flag("rule", &r.name, a.id());
                    }
                }
            }
        }
        if has(Feature::Skills) {
            for s in p.skills.iter().filter(|s| s.targeting.applies_to(a.id())) {
                match s.description.as_deref().filter(|d| !d.trim().is_empty()) {
                    Some(d) => items.push(Item::new("skill", &s.name, &format!("{}{d}", s.name))),
                    None => {
                        items.push(Item::new("skill", &s.name, &s.name));
                        flag("skill", &s.name, a.id());
                    }
                }
            }
        }
        tools.push(ToolBudget {
            id: a.id(),
            name: a.name(),
            items,
        });
    }
    Report { tools, findings }
}

impl Report {
    /// Tools whose total is over `max`.
    pub fn over(&self, max: usize) -> Vec<&ToolBudget> {
        self.tools.iter().filter(|t| t.tokens() > max).collect()
    }

    pub fn to_json(&self, profile: &str, max: Option<usize>) -> Value {
        json!({
            "profile": profile,
            "chars_per_token": CHARS_PER_TOKEN,
            "max_tokens": max,
            "tools": self.tools.iter().map(|t| json!({
                "id": t.id,
                "name": t.name,
                "bytes": t.bytes(),
                "tokens": t.tokens(),
                "over_budget": max.is_some_and(|m| t.tokens() > m),
                "items": t.items.iter().map(|i| json!({
                    "kind": i.kind, "name": i.name, "bytes": i.bytes, "tokens": i.tokens,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "findings": self.findings.iter().map(|f| json!({
                "code": "missing-description",
                "kind": f.kind,
                "name": f.name,
                "tools": f.tools,
            })).collect::<Vec<_>>(),
        })
    }
}

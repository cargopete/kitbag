//! The README and docs must not tell people to install kitbag from npm while no `kitbag`
//! package is published (`npm view kitbag` is a 404). When npm publish lands (issue #45),
//! delete this test along with the README change that advertises it.
use std::fs;
use std::path::{Path, PathBuf};

fn markdown_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = vec![root.join("README.md")];
    for entry in fs::read_dir(root.join("docs")).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().is_some_and(|e| e == "md") {
            out.push(p);
        }
    }
    out
}

/// True for `npx kitbag`, `npm i kitbag`, `npm install -g kitbag` and the like.
fn advertises_npm_install(line: &str) -> bool {
    let words: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || c == '`')
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(2).any(|w| w == ["npx", "kitbag"])
        || words.iter().enumerate().any(|(i, w)| {
            *w == "npm"
                && matches!(words.get(i + 1), Some(&"i" | &"install" | &"add"))
                && words[i + 2..]
                    .iter()
                    .take_while(|a| a.starts_with('-') || **a == "kitbag")
                    .any(|a| *a == "kitbag")
        })
}

#[test]
fn docs_do_not_advertise_an_unpublished_npm_package() {
    let mut hits = Vec::new();
    for path in markdown_files() {
        for (n, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            if advertises_npm_install(line) {
                hits.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "npm install of kitbag advertised:\n{}",
        hits.join("\n")
    );
}

#[test]
fn matcher_catches_the_forms_and_spares_other_tools() {
    for bad in [
        "npx kitbag",
        "`npx kitbag`",
        "npm i kitbag",
        "npm install kitbag",
        "npm install -g kitbag",
        "npm i -g kitbag",
    ] {
        assert!(advertises_npm_install(bad), "{bad}");
    }
    for ok in [
        "npx -y docs-mcp",
        "npx some-server",
        "npm install -g other-tool",
        "cargo install kitbag",
    ] {
        assert!(!advertises_npm_install(ok), "{ok}");
    }
}

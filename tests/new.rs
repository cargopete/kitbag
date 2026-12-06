//! `kitbag new rule|skill|command`: scaffolds that load, and never overwrite.

mod common;

use std::fs;

use common::*;
use predicates::str::contains;

fn profile(sb: &Sandbox) {
    sb.cli()
        .args(["init", "p"])
        .current_dir(sb.path(""))
        .assert()
        .success();
}

fn new(sb: &Sandbox, args: &[&str]) -> assert_cmd::assert::Assert {
    sb.cli()
        .arg("new")
        .args(args)
        .current_dir(sb.path(""))
        .assert()
}

#[test]
fn each_kind_writes_a_file_that_loads() {
    let sb = Sandbox::empty();
    profile(&sb);
    new(&sb, &["rule", "r1", "p"])
        .success()
        .stdout(contains("Created rule 'r1'"));
    new(&sb, &["skill", "s1", "p"]).success();
    new(&sb, &["command", "c1", "p"]).success();
    assert!(sb.read("p/rules/r1.md").contains("Write the rule here."));
    assert!(sb.read("p/skills/s1/SKILL.md").contains("name: s1\n"));
    assert!(sb.read("p/commands/c1.md").contains("$ARGUMENTS"));
    sb.cli()
        .args(["doctor", "p"])
        .current_dir(sb.path(""))
        .assert()
        .success();
}

#[test]
fn second_run_refuses_and_keeps_content() {
    let sb = Sandbox::empty();
    profile(&sb);
    new(&sb, &["rule", "r1", "p"]).success();
    fs::write(sb.path("p/rules/r1.md"), "mine\n").unwrap();
    new(&sb, &["rule", "r1", "p"])
        .code(2)
        .stderr(contains("already exists; not overwriting"));
    assert_eq!(sb.read("p/rules/r1.md"), "mine\n");
    new(&sb, &["skill", "s1", "p"]).success();
    new(&sb, &["skill", "s1", "p"]).code(2);
}

#[test]
fn dry_run_writes_nothing() {
    let sb = Sandbox::empty();
    profile(&sb);
    new(&sb, &["command", "c1", "p", "--dry-run"])
        .success()
        .stdout(contains("Would create commands/c1.md"));
    assert!(!sb.path("p/commands/c1.md").exists());
}

#[test]
fn invalid_names_are_refused() {
    let sb = Sandbox::empty();
    profile(&sb);
    for bad in [
        "../x", "a b", ".hidden", "name.", "", "con", "nul", "aux", "CON",
    ] {
        for kind in ["rule", "skill", "command"] {
            new(&sb, &[kind, bad, "p"]).code(2);
        }
    }
    assert!(!sb.path("p/rules/x.md").exists());
    assert!(!sb.path("x.md").exists());
    assert_eq!(fs::read_dir(sb.path("p/rules")).unwrap().count(), 1);
    for gone in [
        "rules/con.md",
        "rules/nul.md",
        "skills/con",
        "commands/aux.md",
    ] {
        assert!(!sb.path(&format!("p/{gone}")).exists(), "{gone}");
    }
    sb.cli()
        .arg("doctor")
        .arg("p")
        .current_dir(sb.path(""))
        .assert()
        .success();
}

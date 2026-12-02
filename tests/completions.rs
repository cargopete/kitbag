//! `kitbag completions <shell>`: the scripts, and where the shell is certain to
//! exist on the platform, real completion in it.

mod common;

use common::*;
use predicates::str::contains;

fn script(shell: &str) -> String {
    let sb = Sandbox::empty();
    let out = sb.cli().args(["completions", shell]).assert().success();
    let out = out.get_output();
    assert!(out.stderr.is_empty(), "{shell}: unexpected stderr");
    assert!(
        std::fs::read_dir(sb.home()).unwrap().next().is_none(),
        "{shell}: completions wrote into the home directory"
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// Every canonical target id must be in the script, so a new adapter can't be
/// left out.
fn assert_has_target_ids(script: &str) {
    for id in kitbag::adapters::ids() {
        assert!(script.contains(id), "target id {id} missing");
    }
    assert!(script.contains("detected"));
}

#[test]
fn bash() {
    let s = script("bash");
    assert!(s.starts_with("_kitbag() {"));
    assert!(s.contains("complete -F _kitbag"));
    assert_has_target_ids(&s);
}

#[test]
fn zsh() {
    let s = script("zsh");
    assert!(s.starts_with("#compdef kitbag"));
    assert_has_target_ids(&s);
}

#[test]
fn fish() {
    let s = script("fish");
    assert!(s.contains("complete -c kitbag"));
    // A `$` in value help is a fish syntax error.
    assert!(s.contains("never\\t'Never write secret values; leave `{VAR}`"));
    assert_has_target_ids(&s);
}

#[test]
fn powershell() {
    let s = script("powershell");
    assert!(s.contains("Register-ArgumentCompleter -Native -CommandName 'kitbag'"));
    assert!(s.contains("'apply --to' = "));
    assert!(s.contains("'sessions export --from' = 'claude-code codex'"));
    assert_has_target_ids(&s);
}

#[test]
fn elvish() {
    let s = script("elvish");
    assert!(s.contains("set edit:completion:arg-completer[kitbag]"));
    assert!(s.contains("&'apply --to'="));
    assert!(s.contains("&'sessions export --from'=[claude-code codex]"));
    assert_has_target_ids(&s);
}

#[test]
fn unknown_shell_is_refused() {
    Sandbox::empty()
        .cli()
        .args(["completions", "tcsh"])
        .assert()
        .code(2)
        .stderr(contains("tcsh"));
}

/// Offering ids for completion must not restrict what the parser accepts.
#[test]
fn comma_lists_and_aliases_still_parse() {
    let sb = Sandbox::empty();
    sb.cli().args(["init", "p"]).assert().success();
    sb.cli()
        .args(["apply", "p", "--to", "claude,cursor", "--dry-run"])
        .assert()
        .success();
}

/// Runs the real bash (3.2 on macOS) on the script and asks it to complete the
/// last word of `line`.
#[cfg(unix)]
#[test]
fn bash_completes_for_real() {
    let sb = Sandbox::empty();
    let file = sb.tmp.path().join("kitbag.bash");
    std::fs::write(&file, script("bash")).unwrap();
    let complete = |line: &[&str]| -> Vec<String> {
        let run = r#"source "$1"; shift
COMP_WORDS=("$@"); COMP_CWORD=$(($# - 1))
_kitbag kitbag "${COMP_WORDS[COMP_CWORD]}" "${COMP_WORDS[COMP_CWORD-1]}"
printf '%s\n' "${COMPREPLY[@]}""#;
        let out = std::process::Command::new("bash")
            .args(["--norc", "--noprofile", "-c", run, "bash"])
            .arg(&file)
            .args(line)
            .output()
            .unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    };
    assert_eq!(complete(&["kitbag", "compl"]), ["completions"]);
    assert_eq!(complete(&["kitbag", "completions", "z"]), ["zsh"]);
    for sub in ["apply", "diff", "inspect", "status", "sync", "doctor"] {
        assert_eq!(
            complete(&["kitbag", sub, "--to", "curs"]),
            ["cursor"],
            "{sub}"
        );
    }
    assert_eq!(complete(&["kitbag", "capture", "--from", "cod"]), ["codex"]);
    assert_eq!(complete(&["kitbag", "sync", "--from", "det"]), [""]);
    assert_eq!(
        complete(&["kitbag", "sessions", "export", "--from", ""]),
        ["claude-code", "codex"]
    );
}

/// Presses Tab in an interactive zsh on a pseudo-terminal. macOS only: zsh is
/// not on every Linux runner.
#[cfg(target_os = "macos")]
#[test]
fn zsh_completes_for_real() {
    let sb = Sandbox::empty();
    std::fs::write(sb.tmp.path().join("_kitbag"), script("zsh")).unwrap();
    let run = r#"zmodload zsh/zpty
zpty z zsh -f -i
zpty -w z "fpath=($1 \$fpath); autoload -U compinit; compinit -u -D; PS1='> '; echo REA''DY"
zpty -r z out '*READY*'
check() {
  zpty -w -n z "$1"$'\t'
  local all= chunk i
  for i in {1..200}; do
    while zpty -r -t z chunk; do all+=$chunk; done
    [[ $all == *$2* ]] && break
    sleep 0.05
  done
  [[ $all == *$2* ]] || { print -r -- "no '$2' after '$1': $all"; exit 1 }
  zpty -w -n z $'\C-u'
}
check 'kitbag compl' 'kitbag completions'
check 'kitbag apply --to curs' 'apply --to cursor'
check 'kitbag capture --from open' '--from opencode'
print OK"#;
    let out = std::process::Command::new("/bin/zsh")
        .args(["-f", "-c", run, "zsh"])
        .arg(sb.tmp.path())
        .env("TERM", "dumb")
        .output()
        .unwrap();
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("OK"),
        "{out:?}"
    );
}

/// Loads the script in PowerShell 7 and asks `TabExpansion2`. Windows only:
/// `pwsh` is part of every Windows runner.
#[cfg(windows)]
#[test]
fn powershell_completes_for_real() {
    let sb = Sandbox::empty();
    let file = sb.tmp.path().join("kitbag.ps1");
    std::fs::write(&file, script("powershell")).unwrap();
    let run = format!(
        r#"$ErrorActionPreference = 'Stop'
. '{}'
foreach ($line in 'kitbag compl', 'kitbag apply --to curs', 'kitbag apply ./p --to curs', 'kitbag --home x capture --from cod', 'kitbag sessions export --from ') {{
    (TabExpansion2 $line $line.Length).CompletionMatches.CompletionText -join ' '
}}"#,
        file.display()
    );
    let out = std::process::Command::new("pwsh")
        .args(["-NoProfile", "-NonInteractive", "-Command", &run])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            "completions",
            "cursor",
            "cursor",
            "codex",
            "claude-code codex"
        ],
        "{out:?}"
    );
}

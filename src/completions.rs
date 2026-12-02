//! Shell completion scripts.

use clap::builder::{PossibleValue, PossibleValuesParser};
use clap::{Arg, Command};
use clap_complete::Shell;

use crate::adapters;

/// The completion script for `shell`. `cmd` is a throwaway copy of the CLI: the
/// ids are attached to it only, since as parser values they would reject comma
/// lists and aliases.
pub fn script(shell: Shell, cmd: Command) -> String {
    let mut cmd = cmd.mut_subcommands(|sub| {
        sub.mut_args(|arg| {
            let takes_ids = matches!(arg.get_long(), Some("to" | "from"))
                && arg.get_possible_values().is_empty();
            if !takes_ids {
                return match shell {
                    Shell::Fish => without_dollars(arg),
                    _ => arg,
                };
            }
            let mut ids = adapters::ids();
            let list = arg
                .get_value_names()
                .is_some_and(|n| n.iter().any(|n| n == "IDS"));
            if list {
                ids.extend(["all", "detected"]);
            }
            arg.value_parser(PossibleValuesParser::new(ids))
        })
    });
    let mut out = Vec::new();
    clap_complete::generate(shell, &mut cmd, "kitbag", &mut out);
    let out = String::from_utf8_lossy(&out).into_owned();
    // clap_complete leaves option values out of these two.
    match shell {
        Shell::PowerShell => powershell_values(&out, &flag_values(&cmd)),
        Shell::Elvish => elvish_values(&out, &flag_values(&cmd)),
        _ => out,
    }
}

/// clap_complete puts value help inside a double-quoted fish string without
/// escaping it, so a `${VAR}` there stops fish from loading the whole script.
fn without_dollars(arg: Arg) -> Arg {
    let values = arg.get_possible_values();
    let dollar = |v: &PossibleValue| v.get_help().is_some_and(|h| h.to_string().contains('$'));
    if !values.iter().any(dollar) {
        return arg;
    }
    let values: Vec<PossibleValue> = values
        .into_iter()
        .map(
            |v| match v.get_help().map(|h| h.to_string().replace('$', "")) {
                Some(help) => v.help(help),
                None => v,
            },
        )
        .collect();
    arg.value_parser(PossibleValuesParser::new(values))
}

/// ("apply --to", values) for every `--to` / `--from` below `cmd`.
fn flag_values(cmd: &Command) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    for sub in cmd.get_subcommands() {
        for arg in sub.get_arguments() {
            if let Some(long @ ("to" | "from")) = arg.get_long() {
                let values = arg.get_possible_values();
                let values = values.iter().map(|v| v.get_name().to_string()).collect();
                found.push((format!("{} --{long}", sub.get_name()), values));
            }
        }
        for (key, values) in flag_values(sub) {
            found.push((format!("{} {key}", sub.get_name()), values));
        }
    }
    found
}

fn powershell_values(script: &str, values: &[(String, Vec<String>)]) -> String {
    let table: String = values
        .iter()
        .map(|(key, v)| format!("        '{key}' = '{}'\n", v.join(" ")))
        .collect();
    let block = format!(
        r#"    $values = @{{
{table}    }}
    $before = @($commandAst.CommandElements | Where-Object {{ $_.Extent.EndOffset -lt $cursorPosition }} | ForEach-Object {{ $_.Extent.Text }})
    if ($before.Count -ge 3) {{
        $i = if ($before[1] -eq '--home') {{ 3 }} else {{ 1 }}
        $path = $before[$i]
        if ($path -eq 'sessions') {{ $path = "$path $($before[$i + 1])" }}
        $found = $values["$path $($before[-1])"]
        if ($found) {{
            return $found -split ' ' | Where-Object {{ $_ -like "$wordToComplete*" }} |
                ForEach-Object {{ [CompletionResult]::new($_) }}
        }}
    }}

"#
    );
    insert_before(script, "    $completions = @(switch", &block)
}

fn elvish_values(script: &str, values: &[(String, Vec<String>)]) -> String {
    let table: String = values
        .iter()
        .map(|(key, v)| format!("        &'{key}'=[{}]\n", v.join(" ")))
        .collect();
    // `return` would be an exception here: this is a lambda, not an `fn`.
    let block = format!(
        r#"    var values = [
{table}    ]
    var key = ''
    if (>= (count $words) 4) {{
        var i = 1
        if (eq $words[1] '--home') {{ set i = 3 }}
        var path = $words[$i]
        if (eq $path 'sessions') {{ set path = $path' '$words[(+ $i 1)] }}
        set key = $path' '$words[-2]
    }}
    if (has-key $values $key) {{
        all $values[$key] | each {{|v| edit:complex-candidate $v }}
    }} else {{
        $completions[$command]
    }}
"#
    );
    script.replacen("    $completions[$command]\n", &block, 1)
}

/// The tests for each shell fail if a clap_complete upgrade moves `marker`.
fn insert_before(script: &str, marker: &str, block: &str) -> String {
    script.replacen(marker, &format!("{block}{marker}"), 1)
}

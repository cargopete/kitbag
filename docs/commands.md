# Commands

[kitbag docs index](README.md) · [project README](../README.md)

## Commands

| Command | What it does |
|---|---|
| `kitbag init [DIR]` | Write a commented starter profile |
| `kitbag capture [--from IDS] [-o DIR] [--dry-run] [--force] [--prune] [--include hooks,memory,secrets] [--secrets-passphrase-file PATH \| --secrets-recipient KEY]` | Read the current setup into a profile (secrets redacted). Writes only into a new or empty directory. `--force` replaces an existing profile's files and leaves anything else in the directory alone; the profile's MCP servers (and rules, commands, skills and agents with `targets` / `disabled_on`) found in no tool are kept unless `--prune`. With several tools, one whose config can't be read is reported and the rest are captured |
| `kitbag disable ITEM [--on IDS] [PROFILE]`, `kitbag enable ...` | Turn an MCP server, rule, command, skill, agent or output style off or on for some tools (default: all) by editing its `targets` / `disabled_on` in a local profile; applies nothing |
| `kitbag diff <SOURCE> [--to IDS] [--exit-code] [--secrets-from PATH] [--remote HOST [--remote-secrets-from HOST_PATH] [--remote-project HOST_PATH]]` | Show exactly what `apply` would change; never writes. With `--remote`, on that host over ssh ([details](remote.md#applying-on-a-remote-host-over-ssh)) |
| `kitbag convert --from IDS --to IDS [--scope user\|project] [--project DIR] [--yes] [--dry-run] [--save-profile DIR]` | Move one tool's setup into others in one step, with no profile to manage: captures `--from` in memory (secrets redacted to `${VAR}` references exactly as `capture` does), shows the plan, asks, and writes `--to` with backups, so `history` lists it and `undo` reverts it. Nothing is kept on disk unless you pass `--save-profile DIR`. A tool can't be on both sides. Takes `apply`'s `--no-overwrite`, `--secrets`, `--allow-risky-settings` and `--apply-hooks` (hooks, memory and secrets bundles are not captured) |
| `kitbag apply <SOURCE> [--to IDS] [--yes] [--dry-run] [--apply-hooks] [--secrets-from PATH] [--remote HOST [--remote-kitbag PATH \| --remote-download] [--remote-secrets-from HOST_PATH \| --remote-include-secrets-age] [--remote-project HOST_PATH]]` | Plan, confirm, write with backups; hooks only with `--apply-hooks` (and, from a git source, `--trust-source`). With `--remote`, copies the profile to the host over ssh and applies it there, with the host's own undo |
| `kitbag inspect <SOURCE> [--to IDS] [--json]` | What a profile or plugin holds, what in it runs commands, reads env vars, installs executables or connects to the network, and (for the tools in `--to`, default `detected`) which files `apply` would write; never writes or starts anything |
| `kitbag inspect <SOURCE> --scan [--threshold SEVERITY] [--format text\|json\|sarif]` | Scan the source's text for risky content; exits 1 on a finding at or over the threshold (default `high`). See [Scanning](safe-apply.md#scanning-a-profile) |
| `kitbag status [SOURCE] [--to IDS] [--exit-code [--strict]] [--json]` | Which managed instructions and rules differ from the profile, or changed since the last apply; never writes |
| `kitbag status SOURCE --check-source [--exit-code] [--json]` | Has the git source moved since the last apply? Asks with `git ls-remote`, so nothing is cloned or written; `--exit-code` exits 1 when it moved |
| `kitbag sync <SOURCE> [--to IDS] [--from ID [--adopt] \| --overwrite]` | Apply without overwriting instructions edited in a tool; pull an edit back with `--from`, and what is only in that tool with `--adopt` |
| `kitbag undo [ID] [--force] [--remote HOST [--remote-kitbag PATH \| --remote-download]]` | Revert the latest (or a specific) apply; with an ID, also an interrupted one. With `--remote`, undoes on the host, using its state directory; uploads nothing |
| `kitbag history [--json]` | List applies |
| `kitbag doctor [SOURCE]` | Check installed tools' configs, a profile, required env vars, risky settings, interrupted applies |
| `kitbag doctor [SOURCE] --mcp-tokens [--mcp-timeout SECS] [--allow-git-mcp [NAMES]] [--trust-source]` | Also start each local MCP server to list its tools, and estimate the tokens its tool definitions take up in each tool |
| `kitbag doctor SOURCE --budget [--to IDS] [--max-tokens N] [--json]` | Bytes and estimated tokens of the always-loaded text (instructions, rule and skill descriptions) per tool; flags missing descriptions; exit 1 only over `--max-tokens` |
| `kitbag doctor --why [DIR] [--to IDS]` | Which instruction files each tool loads in `DIR` (default: the current directory), in order, which it skips and why, and known traps |
| `kitbag secrets list [FILE\|DIR] [--secrets-passphrase-file PATH \| --secrets-identity PATH]` | The variable names in an encrypted `secrets.age` (never values) |
| `kitbag secrets set NAME [FILE\|DIR] --value-file PATH [--secrets-passphrase-file PATH \| --secrets-identity PATH --secrets-recipient KEY]` | Add or replace one variable in `secrets.age` (created if missing); the value comes from a file or stdin (`-`), never the command line, and is never shown |
| `kitbag secrets commit [FILE\|DIR] [--allow-passphrase-commit]` | Opt in to keeping the encrypted `secrets.age` in git: un-ignore and `git add` it (never commits); recipients mode recommended, a passphrase bundle needs the flag and gets a warning |
| `kitbag secrets rotate [FILE\|DIR] [--secrets-passphrase-file PATH \| --secrets-identity PATH] (--new-secrets-passphrase-file PATH \| --new-secrets-recipient KEY)` | Encrypt `secrets.age` again to a new passphrase or new keys; the same variables and token stores, rewritten in place with no plaintext file |
| `kitbag sessions export --from claude-code\|codex -o DIR [--project DIR] [--no-redact] [--force] [--encrypt [--secrets-passphrase-file PATH \| --secrets-recipient KEY]]` | Copy one tool's saved conversations into a local directory, secrets redacted; see [Sessions](sessions.md#sessions-saved-conversations) |
| `kitbag sessions import --to claude-code\|codex DIR [--force] [--secrets-passphrase-file PATH \| --secrets-identity PATH]` | Put an export back into the same tool's own session directory; starts nothing |
| `kitbag list-targets [--json]` | Targets, what they support, which are detected, file locations |
| `kitbag completions <SHELL>` | Print a completion script for bash, zsh, fish, powershell or elvish ([setup](../README.md#install)) |

Common options:

- `--to` / `--from` take target ids (comma-separated; `claude` means `claude-code`), `all`,
  or `detected` (the default).
- `--scope user|project` and `--project DIR` choose between global and per-project config.
- `--secrets resolve|never`, `--no-overwrite`, `--allow-git-mcp [NAMES]`,
  `--allow-risky-settings` (`--trust-source`) and `--apply-hooks` apply to `apply`, `diff` and `inspect`.
- `--path SUBDIR` selects a profile inside a repository.
- `--require-pin` (`apply`, `diff`, `inspect`, `status`, `sync`, `doctor`) refuses a git
  source that names no branch, tag or commit.
- `--home DIR` (or `KITBAG_HOME`) treats `DIR` as the home directory for sandboxes and tests.
  It also ignores `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `XDG_CONFIG_HOME` and `APPDATA`, and
  keeps backups and history in `DIR/.local/state/kitbag` (not `XDG_STATE_HOME` or
  `LOCALAPPDATA`) unless `KITBAG_STATE_DIR` is set, which always wins.

**Sources** are a local profile or plugin directory (see [Plugins](plugins.md#plugins-rules-at-the-root-no-kitbagtoml)) or a git URL to one:

- `github:owner/repo`, `gh:owner/repo/sub/dir#ref`, `github:owner/repo@ref`, `gitlab:` and
  `bitbucket:` shorthands;
- `https://github.com/owner/repo/tree/<ref>/<dir>`;
- any `https://…/repo.git`, `git@host:owner/repo.git`, `ssh://` or `file://` URL, with
  `//sub/dir` to pick a sub-directory and `@ref` or `#ref` at the end to pin it.

A ref is a branch, a tag or a commit SHA, full or abbreviated: `github:you/dotagents@v1.2`,
`github:you/dotagents/work@3f9c2e1`, `https://git.example.com/a.git//sub#main`. `@ref` and
`#ref` mean the same; giving both is an error. The `@` of credentials or an SSH user
(`https://user:token@host/…`, `git@host:…`) is never read as a ref. Without a ref, kitbag
takes the repository's default branch. `--require-pin` refuses such an unpinned git source
(a branch or tag still counts as a pin).

Whatever the ref, kitbag fetches it, checks out the commit it points to and shows that
commit's full SHA in the plan, in `inspect` and in `status`. A successful apply records the
SHA with its transaction. When this machine already applied the same source (the URL and
sub-directory, whatever the ref) at another commit, `apply`, `diff` and `sync` warn that it
moved and print both SHAs before asking to go on, and `status` shows a `source commit` row as
`profile changed`, which `--exit-code` counts as drift. Without a source, `status` names the
commit of each git source it compares against. An apply that finds every file already matching still records the new SHA, in a transaction
with no files, when the source moved; if the SHA is the same, nothing is recorded. Applies
made before kitbag recorded SHAs have none, so there is nothing to compare with until the next one.

kitbag fetches with your own `git` (shallow, no prompts) into a temporary directory that is
removed afterwards; an abbreviated SHA, which `git fetch` can't ask for, fetches the
branches and tags in full to find it. Cleartext `http://` and `git://` sources are refused, because anyone on the
network could swap the profile, and so is an `https://` server that redirects to one; pass
`--allow-insecure-source` to accept them. Credentials in a URL (`https://user:token@host/…`)
are passed to `git` only: plans, errors, `history` and the transaction log show the URL
without them.


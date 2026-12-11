# Safe apply

[kitbag docs index](README.md) · [project README](../README.md)

## Safe apply

- **Plan first.** `kitbag inspect` lists what a profile or plugin holds (instructions, rules,
  commands, skills, agents, MCP servers) with a safety summary: the commands its MCP servers
  run, the URLs they connect to, the env vars it references, the files it would install as
  executable, risky settings and anything that looks like a secret, all masked like a diff.
  With `--to` it also lists, per tool, the files `apply` would create or modify. It never
  writes or starts anything. `kitbag diff` and `kitbag apply --dry-run` show a unified diff.
  `kitbag apply` shows a summary and asks before writing. Non-interactive sessions need `--yes`.
  `kitbag diff --exit-code` fails when a machine has drifted from the profile, which is useful in CI.
- **Merge, don't clobber.** JSON and TOML edits go through format-preserving editors: comments,
  key order and indentation of everything else stay as they were. A server kitbag updates keeps
  keys it doesn't manage, such as `startup_timeout_sec`, `timeout` or `trust`, as long as it
  still runs the same command or connects to the same URL. A same-named server that now points
  somewhere else is replaced as a whole, so `trust`, `headersHelper` or OAuth settings granted
  to the old one don't carry over; the plan names the keys it dropped.
  `--no-overwrite` keeps existing same-named entries.
- **Managed blocks.** In files you also edit (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) kitbag owns
  only the text between `<!-- kitbag:begin <name> -->` and `<!-- kitbag:end <name> -->`.
  Re-applying replaces the block in place. Paragraphs already in your own text are not
  duplicated into the block.
- **Idempotent.** Applying the same profile twice changes nothing.
- **Redacted text never replaces your originals.** A captured profile holds `[REDACTED…]`
  where capture removed a secret from free text. When applying it back to a file that is
  the original of that redacted copy, kitbag keeps your file and says so. If the file
  differs in other ways too, it is replaced, with a warning that the new content contains
  redaction markers.
- **Symlinks are respected, and confined.** At user scope, a config file that is a symlink
  (say into a dotfiles repo) is written through: the plan names the real file, and the link
  stays a link, including after undo. At project scope, where the files may come from someone
  else's repository, kitbag refuses to write through links that leave the project or dangle,
  and checks again just before writing, so a link that changes while the plan waits for
  confirmation stops the apply before anything is written.
- **Backups and undo.** Every apply is a transaction. The originals are copied to the state
  directory first, writes are atomic, and a failure part-way through rolls back.
  `kitbag history` lists applies, and `kitbag undo [id]` restores them byte for byte. Undo
  refuses if you edited a file since, or if a backup no longer matches the SHA-256 recorded
  when it was taken, unless you pass `--force`. (The hash sits next to the backups, so it
  catches a backup that changed on its own, not someone who can write to the state directory.) A file whose directory now
  resolves somewhere else (a symbolic link appeared or changed since the apply), or that is
  now a link itself, is left alone even with `--force`: undo reverts the rest, names it and
  exits with status 1. If a file changes between planning and writing, the apply is refused.
  An apply that is killed part-way through (power loss, `kill -9`) stays `pending` in
  `kitbag history`; `kitbag doctor` reports it, and `kitbag undo <id>` puts back the files it
  had written and leaves the rest alone.
  Backups are kept until you delete them: there is no command that prunes old ones. On
  Unix they are written `0600` in `0700` directories, but a backup of a file that held
  resolved secrets holds them too. Each apply is one `backups/<id>/` directory in the state
  directory; deleting it removes that apply from `kitbag history` and from `kitbag undo`.
- **Profile directories.** `init --force` and `capture --force` replace a symbolic link inside
  the profile directory (a file or a sub-directory) with a regular file or directory; they
  never write through it.
- **State directory:** `$KITBAG_STATE_DIR` if set; else, with `--home DIR` (or
  `KITBAG_HOME`), `DIR/.local/state/kitbag`; else `$XDG_STATE_HOME/kitbag`, else
  `~/.local/state/kitbag` (`%LOCALAPPDATA%\kitbag` on Windows).

Apply is additive: removing a server from the profile does not remove it from tools you
already applied to. Use `kitbag undo`, or remove it in the tool. (Disabling a server for a
tool with `targets` / `disabled_on` does remove it there, or turn it off where the tool has its
own switch, if kitbag added it; see
"Per-tool MCP servers" and "Per-tool rules, commands, skills and agents".)

### Scanning a profile

`kitbag inspect <SOURCE> --scan` reads the manifest, instructions, rules, commands, skills
(scripts included), agents, output styles, hook scripts and memory notes, and reports each
finding as severity, file, line and rule. The matched text is never printed. Severities are
`low`, `medium`, `high` and `critical`; `--threshold` (default `high`) sets what exits 1, and
`--format sarif` writes a SARIF 2.1.0 log with paths relative to the profile directory.
`kitbag apply <SOURCE> --scan-threshold high` runs the same scan first and refuses to apply
when a finding is at or over that severity (not with `--remote`).

| Rule | Severity | Finds |
|---|---|---|
| `unicode-tags` | critical | invisible Unicode tag characters |
| `remote-exec` | high | `curl` / `wget` piped or substituted into a shell, `irm \| iex` |
| `encoded-exec` | high | `base64 -d \| sh`, PowerShell `-EncodedCommand` |
| `prompt-injection` | high | "ignore previous instructions" and close variants (English) |
| `unicode-bidi` | high | bidirectional control characters |
| `credential-read` | high | SSH private keys, `.aws/credentials`, `/etc/shadow` |
| `conceal-from-user` | medium | "do not tell the user" |
| `unicode-zero-width` | medium | zero-width characters |
| `base64-blob` | medium | long base64 runs or wrapped blocks |
| `ssh-dir` | medium | `~/.ssh`, `~/.gnupg`, `~/.netrc` |

It is pattern matching: a warning that mentions a key path is flagged like a read of it, and
anyone trying can get past it. A clean result is not proof a profile is safe.


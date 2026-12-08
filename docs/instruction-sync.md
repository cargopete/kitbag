# Keeping instructions in sync

[kitbag docs index](README.md) · [project README](../README.md)

## Keeping instructions in sync

Each tool reads its own instructions file (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`,
`~/.gemini/GEMINI.md`, project `AGENTS.md`, rule files), and sooner or later one copy gets
edited by hand. Every apply records a hash of each managed block and rule file it leaves in
place (in the state directory, next to the backups), so kitbag can tell who changed what:

```console
$ kitbag status ~/dotagents
  claude-code    instructions           tool edited      ~/.claude/CLAUDE.md
  claude-code    rule rust              in sync          ~/.claude/rules/rust.md
  codex          instructions           profile changed  ~/.codex/AGENTS.md
  cursor         instructions           unsupported
                 Cursor keeps user rules in its settings (app storage), not in files; ...
```

| State | Meaning |
|---|---|
| `in sync` | the tool has what the profile would write |
| `tool edited` | edited in the tool since the last apply; the profile hasn't changed |
| `profile changed` | the profile changed; the tool still has what was last applied |
| `both changed` | both changed (or they differ and there is no record of an apply) |
| `not applied` | in the profile, not in the tool yet |
| `unsupported` | the tool keeps it where kitbag can't read or write (Cursor user rules) |
| `tool only` | a rule file, or text outside kitbag's block, that is only in the tool (see below) |

Without a profile, `kitbag status` shows what changed in each tool since the last apply.
`--exit-code` exits with status 1 on any drift, `--json` prints rows for scripts, and status
never writes.

With a profile, status also lists what a tool has that never made it back to the profile, as
`tool only`:

- a rule file of its own that the profile doesn't have, such as a one-off
  `~/.claude/rules/hotfix.md`, `.cursor/rules/hotfix.mdc` or `~/.grok/rules/hotfix.md` (rule files another profile
  applied are not listed);
- text outside kitbag's block in an instructions file where the profile has its block
  (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`), paragraph by paragraph, when the profile's
  instructions don't already hold it.

```console
  claude-code    rule hotfix            tool only        ~/.claude/rules/hotfix.md
                 rule file only in this tool, not in the profile
  claude-code    unmanaged text         tool only        ~/.claude/CLAUDE.md
                 2 paragraph(s) outside kitbag's block, not in the profile's instructions
```

Your own text around the block is allowed, so `tool only` (like `removed`) is not drift for
`--exit-code`; add `--strict` (`--exit-code --strict`) to count both. `kitbag diff` adds a
note naming them, and `kitbag doctor PROFILE` lists them without counting them as problems.

`kitbag sync <profile>` is `apply` that won't clobber hand edits: it applies `profile changed`
and `not applied` items (with the usual plan, diff, confirmation, backups and undo), but holds
back each managed block or rule file that was edited in the tool (`tool edited` or
`both changed`). Only that item is left alone: the tool's other instructions, rules, MCP
servers, commands and skills are still applied, in the same undoable transaction. The plan
lists each held-back item as `Skipped: claude-code instructions` with a note on how to resolve
it, and sync exits with status 1. Then either:

- `kitbag sync <profile> --from claude-code` pulls that tool's edited block or rule back into
  the profile (`instructions.md`, `rules/*.md`), redacted like `capture` and refused if it
  still looks like it holds a secret, and applies it to the other targets. The profile files
  are part of the same transaction, so `kitbag undo` reverts them too. Only the managed
  block is pulled back, not your own text around it.
- `kitbag sync <profile> --overwrite` replaces the edit with the profile's version (backed up).

`kitbag sync <profile> --from claude-code --adopt` also pulls in that tool's `tool only`
items, so the other tools get them:

- Each rule file becomes `rules/<name>.md`, and the tool's file is rewritten in kitbag's
  format (backed up). The plan warns when that drops something, such as a frontmatter key
  kitbag doesn't carry.
- The text is added to the end of `instructions.md`. It stays where it is in the tool's file:
  apply doesn't repeat in a block a paragraph the file already has, and pulling that block
  back later with `--from` keeps the paragraph in the profile.
- A rule or paragraph that looks like it holds a secret is left out with a warning, so no
  tool gets a redacted copy. So is a rule in a sub-directory (`rules/team/x.md`), and one that
  an earlier apply of this profile wrote and that was taken out of the profile since.

Without `--adopt`, `--from` names them and leaves them.

From a git source, `sync` works like `apply` with all the remote restrictions, and `--from`
is refused, since kitbag can't write back into a repository it cloned.


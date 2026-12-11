# Memory notes

[kitbag docs index](README.md) · [project README](../README.md)

## Memory notes: `memory/` (opt-in)

What an agent has written down about you and your projects. **Off by default**: a bare
`kitbag capture` never reads it, and a profile only holds notes if you ran
`kitbag capture --include memory`. Notes often hold personal or client details, so capture
redacts secrets like the rest of a profile and lists every note it took (with the `type` and
`modified` its own frontmatter gives); read `memory/` before you commit or share the profile.
Memory is captured and applied at user scope only.

```text
memory/<tool>/<scope>/<file>.md
memory/claude-code/<project>/MEMORY.md, <topic>.md   <- ~/.claude/projects/<project>/memory/
memory/codex/user/memories_v2/…                      <- $CODEX_HOME/memories_v2/ (or memories/)
memory/hermes/default/MEMORY.md, USER.md             <- ~/.hermes/memories/
memory/hermes/profile-<name>/MEMORY.md, USER.md      <- ~/.hermes/profiles/<name>/memories/
```

Plain Markdown, no extra metadata: the tool and scope are in the path, and `type` / `modified`
stay in the note's own frontmatter. Docs re-read 2026-11-27 (`code.claude.com/docs/en/memory`,
`learn.chatgpt.com/docs/customization/memories`, `hermes-agent.nousresearch.com/docs/user-guide/features/memory`):

| Tool | Captured | Applied |
| --- | --- | --- |
| Claude Code | `MEMORY.md` and topic files of every `~/.claude/projects/<project>/memory/` | Into a `<project>` folder that already exists here with that name, only files that aren't there (a note that exists and differs is kept, never overwritten; an existing `MEMORY.md` is kept too, so added notes may not be listed in it). The docs say `<project>` is "derived from the git repository" but give no recipe and no portable key such as the remote URL, so notes are keyed by that folder name, a local key: they land only on a machine whose folder has the same name, and kitbag doesn't compute one. A custom `autoMemoryDirectory` (absolute or starting with `~/`, from the managed, project-local, project or user `settings.json`, highest precedence first; those files are read only to find it) is captured as `memory/claude-code/auto-memory-directory/` and applied into the directory the setting names on the target when that directory exists; a relative value is skipped with a note, a directory chosen by a repository's `.claude/settings.json` or `settings.local.json` is neither read nor written while `permissions.blockReadsOutsideWorkingDirectories` is on (Claude Code loads and saves no auto memory there), and kitbag never writes into the managed-policy folder. The project is the one kitbag is run in; `--settings` isn't seen |
| Codex | `*.md` under `$CODEX_HOME/memories/` and `memories_v2/`, as a read-only copy | Never. The docs call these files generated state and say not to rely on editing them by hand; they document no import layout |
| Hermes | `MEMORY.md` and `USER.md` of the default home and of each `profiles/<name>/` | Entries (separated by `§`) the file lacks are added at the end, up to the documented default limits (2,200 and 1,375 characters; raise `memory_char_limit` / `user_char_limit` and apply again for more). Needs the Hermes home (or profile folder) to exist |

A note that still holds a `[REDACTED]` marker is not written (Hermes: that entry is left out). Apply
is additive and `kitbag undo` puts back what it changed; the notes are listed in the plan. They are
read into later sessions as context, so a profile from a **git source** has them withheld unless you
pass `--trust-source`. Notes apply only to their own tool, and only if that tool is among the
targets. A note can carry kitbag's own frontmatter keys (kept in the profile, never written into a
tool's note file, and never set by capture; a re-capture keeps them): `targets` or `disabled_on`
(not both; `only` / `except` are accepted; unknown ids are warned about and ignored) skip the note
when its own tool is left out, and `fold_into_instructions: true` also appends the note's text
(without its frontmatter) to the instructions kitbag already writes for a target that has no memory
store (for instance Gemini CLI's `GEMINI.md`), in the same managed block as the profile's
instructions, so text outside it is untouched. Targeting never copies a note into another tool's
store (a Claude note does not go into Hermes's folder), Claude Code and Hermes are not folded into,
Codex's generated-state notes are never folded, a note with `[REDACTED]` markers is not folded, and a
git source's notes (folds included) still need `--trust-source`. The missing portable `<project>` recipe, Codex's generated memory files,
and the stores below that official docs don't name are dated skips (2026-11-27). Not carried, with the reason: `CLAUDE.local.md` (documented as personal project
*instructions*, not memory); Cursor (its Memories UI was removed in 2.1, nothing on disk); Windsurf
(memories are workspace-bound and the docs name no folder); Gemini CLI (its auto memory page gives
no path); Antigravity (no official page on its knowledge folder); Grok Build (its memory page shows
relative paths only); Copilot (Copilot Memory is stored on GitHub; VS Code's experimental
`.github/copilot-memories.jsonl` has no documented format); Cline's Memory Bank (a convention in
your own project files); Amp, opencode, Roo Code, Continue and Zed document no memory store.


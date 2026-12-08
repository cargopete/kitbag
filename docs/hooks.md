# Hooks

[kitbag docs index](README.md) · [project README](../README.md)

## Hooks: `[[hooks]]` in `kitbag.toml`, and `hooks/`

Hooks are commands a tool runs by itself on an event (before a tool call, when a session
starts ...). That makes them as sensitive as an MCP server's command, so kitbag carries them
only when you ask, at every step. **Eight targets carry them**, each in the file its own docs
name; the others **warn in the plan that the hooks were not written there** (they are never
dropped silently):

| Target | Hook file (user / project) | Scripts go to | Docs |
|---|---|---|---|
| `claude-code` | `settings.json` `hooks` (`~/.claude/`, `.claude/`) | `hooks/kitbag/` next to it | [hooks](https://code.claude.com/docs/en/hooks) |
| `cursor` | `~/.cursor/hooks.json` / `.cursor/hooks.json` | `~/.cursor/hooks/kitbag/` | [hooks](https://cursor.com/docs/agent/hooks) |
| `codex` | `$CODEX_HOME/hooks.json` (default `~/.codex/`) / `.codex/hooks.json` | `hooks/kitbag/` next to it | [hooks](https://developers.openai.com/codex/hooks) |
| `gemini-cli` | `settings.json` `hooks` (`~/.gemini/`, `.gemini/`) | `hooks/kitbag/` next to it | [hooks](https://geminicli.com/docs/hooks/) |
| `grok-build` | `$GROK_HOME/hooks/kitbag.json` (default `~/.grok/`) / `.grok/hooks/kitbag.json` | `hooks/kitbag/` next to it | [hooks](https://docs.x.ai/build/features/hooks) |
| `antigravity` | `~/.gemini/config/hooks.json` / `.agents/hooks.json`, as a hook named `kitbag` | `~/.gemini/config/hooks/kitbag/` | [hooks](https://antigravity.google/docs/hooks) |
| `copilot` | `$COPILOT_HOME/hooks/kitbag.json` (default `~/.copilot/`) / `.github/hooks/kitbag.json` | `hooks/kitbag/` next to it | [hooks reference](https://docs.github.com/copilot/reference/hooks-reference) |
| `hermes` | `$HERMES_HOME/config.yaml` `hooks:` (default `~/.hermes/`), user scope only; shell hooks only | `agent-hooks/kitbag/` next to it | [hooks](https://hermes-agent.nousresearch.com/docs/user-guide/features/hooks) |
| `claude-desktop`, `opencode`, `windsurf`, `zed`, `amp`, `cline`, `roo`, `continue` | not carried: warn | none | see below |

**Why the last row is not carried** (official docs re-read 2026-11-27; the plan warns and names
the reason, nothing is dropped silently):

- **Claude Desktop**: no hook configuration of its own. Claude Code's
  [hooks docs](https://code.claude.com/docs/en/hooks) say the same hook events fire in the Desktop app, from
  Claude Code's `settings.json`, which the `claude-code` target carries.
- **opencode**: hooks exist only as [JavaScript/TypeScript plugins](https://opencode.ai/docs/plugins/);
  plugins are #12, not written here.
- **Amp**: event handlers (`amp.on(...)`) exist only in TypeScript/JavaScript
  [plugins](https://ampcode.com/docs/markdown/customize/plugins) (#12); the manual describes no
  hook file.
- **Cline**: its [hooks page](https://docs.cline.bot/customization/hooks) now says only "See details under
  SDK Plugins". Those are TypeScript code ([SDK plugins](https://docs.cline.bot/sdk/plugins.md): `beforeRun`,
  `beforeTool` ...), with no hook file, so nothing is written. A `.clinerules/hooks/` /
  `~/Documents/Cline/Hooks` script layout is described by third-party mirrors and search
  snippets, but not by the official page kitbag could read today, so it stays unwritten
  (capture still lists `.clinerules/hooks/` as left behind).
- **Windsurf**: its hooks page now redirects to Devin Desktop's docs, which name only
  `.devin/hooks.v1.json` ("in your project or at the user level", no path) and send you to Devin's
  hooks pages for events. Devin folders are parked in #20: kitbag writes no `.devin/`,
  `~/.devin/`, `~/.config/devin/` or `hooks.v1.json`, and no Windsurf hook file.
- **Zed**, **Roo Code**, **Continue**: their docs describe no hooks (Zed's AI docs and
  `llms.txt`, Roo's docs site map, Continue's config reference), so there is no file to write.

Capture reads a Grok Build or Copilot directory's every
`*.json`, and every hook of an Antigravity file that isn't `enabled: false`; apply writes
Grok Build's and Copilot's own `kitbag.json` and Antigravity's own `kitbag` hook, so undo
removes only that. The tools keep their own approval steps: Codex skips a new or changed hook
until you trust it with `/hooks`, Gemini CLI warns before running a project hook it hasn't
seen, Grok Build runs project hooks only in a trusted folder, and Copilot loads repository
hooks only for an admitted workspace. kitbag doesn't bypass any of them.

```toml
[[hooks]]
event = "pre-tool"                    # a neutral event name, see below
matcher = "Bash"                      # optional, as the tool reads it
command = "{{hooks_dir}}/typecheck.sh"
timeout = 30                          # optional, seconds

[hooks.extra]                         # the tool's other keys, kept as they are
statusMessage = "Type-checking"
```

A script a hook runs lives in the profile's `hooks/` directory (`hooks/typecheck.sh`), and
`{{hooks_dir}}` stands for where it is written on apply, so the profile holds no absolute path
of the machine it came from. `hooks.extra` keeps every other key of the tool's entry (Claude
Code's `args`, `shell`, `async`, `if`, `statusMessage` ...). Neutral events are
`session-start`, `session-end`, `prompt-submit`, `pre-tool`, `post-tool`, `post-tool-failure`,
`permission-request`, `notification`, `stop`, `subagent-start`, `subagent-stop`, `pre-compact`
and `post-compact`; an event only one tool has is `<target>:<Name>` (for example
`claude-code:FileChanged` or `cursor:beforeShellExecution`) and applies to that tool only.
Each tool maps the neutral names it has an equivalent for (Cursor's `pre-tool` is `preToolUse`,
Gemini CLI's is `BeforeTool`, Copilot's `stop` is `agentStop`); Gemini CLI's `BeforeAgent` and
`AfterAgent` and Antigravity's `Stop`, `PreInvocation` and `PostInvocation` have no documented
counterpart, so they are carried only as `gemini-cli:…` / `antigravity:…`. A target without an
equivalent for an event reports the hook; it is not guessed. A matcher is written as it is:
tools name their tools differently, so the plan warns to check it. Of the keys in `hooks.extra`,
each tool gets only those its docs list (Cursor `failClosed` and `loop_limit`, Codex
`statusMessage`, `async`, `commandWindows` and `additionalContextLimit`, Gemini CLI `name` and
`description`, Copilot `cwd` and `env`); a hook with another key is not written to that tool
(with a note), except labels such as `statusMessage`, which are left off. Gemini CLI takes
`timeout` in milliseconds and Copilot `timeoutSec`; kitbag converts. In a project, Antigravity's docs say nothing about what a hook command runs relative to, so a
hook that runs a script there is not written (user scope works).

**Hermes Agent** has four hook systems; kitbag carries only its
[shell hooks](https://hermes-agent.nousresearch.com/docs/user-guide/features/hooks), the `hooks:`
block of `config.yaml`, where each event (`pre_tool_call`, `post_tool_call`, `pre_llm_call`,
`on_session_start` ...) has a list of `{matcher, command, timeout, fail_closed}` entries. Hermes
documents no project hook file, so hooks are written at user scope only (at project scope the
plan says so and writes nothing); `HERMES_HOME` is honoured. The neutral events it has an
equivalent for are `session-start` (`on_session_start`), `prompt-submit` (`pre_llm_call`, which
Hermes's docs name as the counterpart of Claude Code's `UserPromptSubmit`), `pre-tool`,
`post-tool`, `subagent-start` and `subagent-stop`; `stop`, `post-tool-failure`, `notification`,
`permission-request` and `pre-compact` have none and are reported, and so are `session-end` and
`post-compact`, because Hermes's docs don't tie its `on_session_finalize` (teardown) or
`post_compaction` to them. Its own events are `hermes:<event>`: `hermes:on_session_finalize`,
`hermes:post_compaction`, `hermes:on_session_end` (which fires after every turn), or any other of its events, such as
`hermes:post_llm_call`. A matcher is written only for `pre_tool_call` and
`post_tool_call`, the events Hermes applies it to; its `fail_closed` (and Cursor's `failClosed`)
is kept. kitbag edits `config.yaml` in place: the entries of an event it adds to are rewritten
(comments inside that event's list go, and your own entries there may be re-quoted), and your other events, `hooks_auto_accept`, MCP servers
and comments stay; a layout it can't edit in place (for example `hooks:` written as a one-line
flow mapping) is reported and left alone. Scripts go to `~/.hermes/agent-hooks/kitbag/`, the
directory Hermes's docs suggest, and never to `~/.hermes/hooks/`, where Hermes loads gateway
hooks. **Hermes asks you to approve each new hook** (`hermes chat` prompts the first time; the
gateway, cron and CI need `--accept-hooks`, `HERMES_ACCEPT_HOOKS=1` or an entry in
`shell-hooks-allowlist.json`), and kitbag neither writes that file nor sets `hooks_auto_accept`,
so applied hooks wait for your approval (`hermes hooks list`). Not carried, and left as they
are: **outbound webhooks** (`hooks.outbound` in the same block, never overwritten or removed),
**gateway hooks** (`~/.hermes/hooks/<name>/HOOK.yaml` + `handler.py`) and **plugin hooks**
(`ctx.register_hook()`); capture warns when it finds any of them.

**Capture** (`kitbag capture --include hooks`). Without the flag, hooks are counted and left
out, as before. With it, kitbag reads the hooks of every tool in the table above, from the
files listed there (for Claude Code, `~/.claude/settings.json`, or `.claude/settings.json` with
`--project`; `settings.local.json` is machine-specific and not read). It keeps `command` hooks; `http`, `mcp_tool`, `prompt` and
`agent` hooks, and events kitbag doesn't know, are reported and left out. When a command runs
a file (the command itself, or the file handed to `bash`, `sh`, `node`, `python3` and other
interpreters) that sits in the tool's config directory (or the project), the file is copied
to `hooks/` and the command rewritten to `{{hooks_dir}}/<path>`. Files it sources or calls in
turn are not followed. A script outside that directory is not copied, with a warning. Commands
and scripts are redacted like other text, and scripts that look like secret files are skipped.

**Apply** (`kitbag apply --apply-hooks`). Without `--apply-hooks` nothing is written for
hooks, with `--yes` or without: the plan lists every hook with its command in full and says
where its script is in the profile. With it, scripts go to the `hooks/kitbag/` directory in the
table above (`~/.claude/hooks/kitbag/`, `.claude/hooks/kitbag/` in a project ...), marked
executable where they were, and the hooks are added to the tool's hook file (an existing entry
with the same event, matcher and command is updated, others stay). In a project the command
reaches the scripts through what the tool documents: `${CLAUDE_PROJECT_DIR}`,
`${GEMINI_PROJECT_DIR}`, `${GROK_WORKSPACE_ROOT}`, `$(git rev-parse --show-toplevel)` for Codex,
a path relative to the project for Cursor and Copilot (with `cwd` set). Apply is additive: a profile without hooks removes none, and
`kitbag undo` puts back the settings and removes the script files kitbag wrote. A second apply
with nothing changed is "Up to date". A hook (or script) that capture removed a secret from
is not applied: edit it in the profile to read the secret from the environment. `kitbag
inspect`, `diff`, `sync` and `status` list hooks (`status` marks each `in sync`, `changed`,
`not applied` or `unsupported`, and lists the ones a git source withholds); `--dry-run` never
writes. If the profile has hooks and a target has no place for them, or no equivalent event, the
plan warns and says what it did not write.

**From a git source, `--apply-hooks` is not enough: it also needs `--trust-source`.** Without
both, the plan lists the hooks it withheld, command in full, and nothing is written for them.
This is on top of the removal of `hooks` from skill, command and agent frontmatter described
above, which still applies.

**Doctor.** Every hook kitbag applies is recorded with a hash of its entry and of its scripts
(`applied-hooks.json` in the state directory). `kitbag doctor` reports one that no longer
matches ("this hook no longer matches what kitbag applied") and counts it as a problem. Hooks
you added yourself are not looked at. Hook commands are never resolved from the environment by
kitbag: `${VAR}` stays in the command for the shell to expand, so no hook file holds a secret
kitbag resolved. Shell scripts need LF line endings to run; on Windows keep `hooks/*.sh` as LF
(`* text eol=lf` in the profile's `.gitattributes`).


# The profile format

[kitbag docs index](README.md) · [project README](../README.md)

## The profile format

A profile is a directory you can read, diff and review in a pull request:

```text
my-profile/
├── kitbag.toml            # manifest: MCP servers + per-tool settings
├── instructions.md        # always-on instructions -> CLAUDE.md / AGENTS.md / GEMINI.md
├── rules/
│   ├── rust.md            # scoped or on-demand rules (frontmatter below)
│   └── security-review.md
├── commands/
│   └── review.md          # reusable prompts / slash commands
├── skills/
│   └── release-notes/     # Agent Skills: SKILL.md + any supporting files
│       └── SKILL.md
├── agents/
│   └── reviewer.md        # custom agents (GitHub Copilot)
├── output-styles/
│   └── terse.md           # output styles (Claude Code; Hermes personalities)
├── hooks/
│   └── typecheck.sh       # scripts the [[hooks]] of kitbag.toml run (optional)
├── memory/
│   └── claude-code/…      # memory notes, only with `capture --include memory` (optional)
└── secrets.age            # encrypted secret values, only with `capture --include secrets` (optional, gitignored unless you run `kitbag secrets commit`)
```

Every file is optional except `kitbag.toml`. A directory without one but with `rules/` at its
root is read as a [plugin](plugins.md#plugins-rules-at-the-root-no-kitbagtoml).

### `kitbag.toml`

```toml
kitbag = 1                    # format version (required)
name = "my-setup"             # required; also the id of managed blocks
description = "Optional"

[mcp_servers.github]          # stdio server
command = "npx"
args = ["-y", "@modelcontextprotocol/server-github"]
env = { GITHUB_PERSONAL_ACCESS_TOKEN = "${GITHUB_PERSONAL_ACCESS_TOKEN}" }
# cwd = "/path"               # working directory (Codex, Gemini CLI, Antigravity, opencode, Grok Build)

[mcp_servers.linear]          # remote server; transport inferred from `url`
url = "https://mcp.linear.app/mcp"
headers = { Authorization = "Bearer ${LINEAR_API_KEY}" }
# transport = "sse"           # stdio | http | sse (only needed for legacy SSE)
# targets = ["claude-code"]   # only these tools (see "Per-tool MCP servers")
# disabled_on = ["cursor"]    # or every tool except these (also for rules, commands, skills, agents, output styles)
# tools_allow = ["get_issue"] # only these MCP tools (see "MCP tool allow and deny lists")
# tools_deny = ["delete_*"]   # never these; deny beats allow
# disabled = true             # keep the definition; Codex and Grok Build write enabled = false, Antigravity and opencode disabled = true, others skip it

[settings.claude-code]        # per-tool settings, allow-listed keys only
model = "opus"
permissions = { allow = ["Bash(cargo test:*)"], deny = ["Read(./.env)"] }

[settings.codex]
model_reasoning_effort = "high"
```

Unknown keys are rejected with a precise error rather than silently ignored. The format is
versioned (`kitbag = 1`). Future incompatible changes will bump the number, and older kitbag
releases will refuse newer profiles instead of misreading them.

**Config schemas: `[targets.<id>]`.** A tool's own config format can change under a profile
(opencode 2 moved its MCP servers from `mcp.<name>` to `mcp.servers.<name>`), so capture records
which format a tool's files were in, for the tools where the files say so:

```toml
[targets.opencode]
schema = "v2"        # opencode: "v1" (mcp.<name>, `enabled`) or "v2" (mcp.servers.<name>, `disabled`)

[targets.continue]
schema = "v1"        # Continue: the `schema:` of ~/.continue/config.yaml (v1 is the only one its docs give)
```

Only those two tools declare schemas today; for the rest nothing is recorded, and a profile
without `[targets]` applies exactly as before. A tool with no servers or other content in the
profile, or whose files don't show a schema (an opencode config with no MCP servers), records
none. Nothing is run to find out: kitbag reads the config file it reads anyway. The tool's
version number is not recorded.

What `apply` does with it, per tool, checked against the tool's config on this machine:

| Profile says | The tool's config uses | `apply` |
|---|---|---|
| nothing, or the same | anything kitbag writes | as before |
| a schema kitbag knows | another one it knows | writes the profile in the tool's schema, and says so (opencode: `v1` ↔ `v2`; a server is the same in a profile either way, and `${VAR}` references are kept as they are, never resolved) |
| a schema kitbag doesn't know (a newer kitbag's, or a typo) | anything | **refuses the whole apply**, with nothing written, also for a git source and with `--trust-source` |
| anything | a schema kitbag can't write (`schema: v2` in Continue's `config.yaml`) | skips that tool with a warning and leaves its files alone; the other tools are applied |

`kitbag doctor` shows the schema of each tool it finds, and with a profile lists a mismatch
(`opencode: captured from schema 'v2', the installed tool uses 'v1'; apply writes 'v1'`) or a
claim it would refuse; the refusal is a problem (exit 1). The format number stays `kitbag = 1`:
the section is an addition, but kitbag 0.1.10 and older reject `[targets]` as an unknown key
("unknown field"), so a profile captured from opencode or Continue with this kitbag does not
load there. There is no `kitbag migrate`: the profile holds servers in kitbag's own shape, so
rewriting the label would change nothing a tool reads. Recapture to update the recorded schema.
Schemas for the other targets, and a tool version number, are dated skips (2026-11-27): official
docs don't name a kitbag-writable schema or version field for them (Gemini CLI's flat-to-nested
settings move still has no mapping).

**Per-tool MCP servers.** One shared profile can keep a heavy server out of the tools that
don't need it. `targets` lists the only tools a server is applied to; `disabled_on` lists the
tools it is kept out of. Use one or the other, not both, and give `targets` at least one tool.
Target names are those of `kitbag list-targets` (`claude-code`, `cursor`, `codex`,
`gemini-cli`, `claude-desktop`, `antigravity`, `opencode`, `copilot`, `grok-build`, `windsurf`, `zed`, `hermes`, `amp`, `cline`, `roo`, `continue`). An unknown name (a typo, or a tool from a newer
kitbag) is a warning that lists the valid ones, and the name is ignored: it matches no tool.
`only` and `except` still load as older names for the same fields (an empty `only` still means
no restriction, with a warning); set each field under one name, not both. Capture writes the new
names. kitbag 0.1.2 and older don't know `targets` / `disabled_on` and refuse a profile that
uses them ("unknown field"), so keep `only` / `except` in a profile shared with people on those
versions.

```toml
[mcp_servers.playwright]       # browser work in Claude Code only
command = "npx"
args = ["@playwright/mcp@latest"]
targets = ["claude-code"]

[mcp_servers.context7]         # everywhere but Cursor
command = "npx"
args = ["-y", "@upstash/context7-mcp"]
disabled_on = ["cursor"]
```

The plan notes each server it skips (`MCP server 'playwright' skipped on cursor: disabled in
profile`). If kitbag applied a server to a tool earlier and the profile now disables it there,
apply turns it off with the tool's own switch where the tool has one (table below), keeping the
entry, and removes it otherwise. Either way it makes a backup, so `kitbag undo` puts it back.
It only does so when kitbag's own records (`applied-servers.json` in the state directory) show that an apply of
the same profile (the same name, from the same directory or git URL) wrote that entry and it
hasn't been edited since. A git URL is compared as written; only shorthand such as
`github:owner/repo` is expanded (to `https://github.com/owner/repo.git`), so
`https://github.com/o/r`, `https://github.com/o/r.git` and `https://github.com/o/r/` count as
different sources, and a server one of them added is left in place when another disables it.
To tell an edit, the records keep a SHA-256 of each whole entry as written. Where secrets are
resolved into a tool's config (Claude Desktop, Antigravity, and Codex fields it can't read
from the environment), that hash is taken over the resolved values; the values themselves are
not stored, and the file is created `0600`. A server you added by hand, one another profile added, or one you
edited stays, and the plan says why. From a git source, removing a server needs the same
opt-in as adding one (`--allow-git-mcp <names>` or `--trust-source`); without it the plan lists
it under "MCP servers not removed" and leaves it. A server that becomes enabled for a tool again
is an addition like any other: the switch is cleared. `capture --force` into an existing profile keeps the `targets`
and `disabled_on` of the servers it captures again, and keeps the profile's servers it found in
no tool (disabled everywhere, or for a tool not installed on this machine), with a note naming
them; `--prune` drops those instead.

**MCP tool allow and deny lists.** Say once which of a server's tools a tool may use:

```toml
[mcp_servers.github]
command = "npx"
args = ["-y", "@modelcontextprotocol/server-github"]
tools_allow = ["get_issue", "list_issues"]   # names or * / ? globs
tools_deny = ["delete_*"]                    # deny beats allow
```

kitbag translates them only where the tool's documentation shows a key (one page per tool,
checked 2026-12-02). `list-targets` shows this in its `mcp-tool-filter` column:

| Target | Written as | Not expressible (the plan says `unsupported`) |
|---|---|---|
| `claude-code` | `mcp__<server>__<tool>` rules in `permissions.deny` of `settings.json` ([docs](https://code.claude.com/docs/en/permissions)) | `tools_allow` (allow rules only skip the prompt); `?` globs; a server name containing `__` or ending in `_` |
| `codex` | `enabled_tools`, `disabled_tools` ([docs](https://learn.chatgpt.com/docs/config-file/config-reference)) | globs (`*` in `tools_deny` is written as `enabled_tools = []`: no tools) |
| `gemini-cli` | `includeTools`, `excludeTools` ([docs](https://geminicli.com/docs/tools/mcp-server/)) | globs (`*` in `tools_deny` is written as `includeTools: []`: no tools) |
| `antigravity` | `enabledTools`, `disabledTools` ([docs](https://antigravity.google/docs/mcp)) | globs. Its docs don't say which list wins, so denied tools are also taken out of the allow list, unless that would empty it. Nor do they say what an empty list does: `*` in `tools_deny` with no exact `tools_allow` is written as `enabledTools: []`, and the plan says to check it |
| `copilot` | `tools` in `~/.copilot/mcp-config.json`, user scope only ([docs](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers)) | globs; `tools_deny` (other than `*`, written as `[]`: no tools) when neither the profile nor the entry has an allow list to take it out of; project scope |
| `hermes` | `tools.include`, `tools.exclude` ([docs](https://hermes-agent.nousresearch.com/docs/reference/mcp-config-reference)) | nothing; `include` wins there, so denied tools are also taken out of it. If none is left, `include: [kitbag-allows-no-tools]` (a name no tool has) is written, never `[]`, which Hermes up to v2026.8.19 reads as no filter ([v2026.8.27](https://github.com/NousResearch/hermes-agent/tree/v2026.8.27) reads it as no tools) |
| `roo` | `disabledTools` ([docs](https://roocodeinc.github.io/Roo-Code/features/mcp/using-mcp-in-roo)) | `tools_allow`; globs |
| `cursor` | none: the [docs page](https://cursor.com/docs/context/mcp) redirected to one with no per-tool key | both lists |
| `grok-build` | none: no per-tool key on [its page](https://docs.grok.com/build/features/mcp-servers) | both lists |
| `claude-desktop` | none ([page](https://modelcontextprotocol.io/docs/develop/connect-local-servers)) | both lists |
| `opencode` | none: its [page](https://opencode.ai/docs/mcp-servers/) shows a top-level `permissions` rule list, not a server key, and does not say how rules rank | both lists |
| `windsurf` | none: its [page](https://docs.devin.ai/windsurf/plugins/cascade/mcp) names `disabledTools` in a note without saying where it goes | both lists |
| `zed` | none: its [page](https://zed.dev/docs/ai/mcp) puts tool switches in agent profiles and permissions, not on the server | both lists |
| `amp` | none: its [page](https://ampcode.com/docs/customize/mcp) shows no per-tool key for a local server | both lists |
| `cline` | none: `autoApprove` only skips the prompt ([page](https://docs.cline.bot/mcp/configuring-mcp-servers)) | both lists |
| `continue` | none ([page](https://docs.continue.dev/customize/deep-dives/mcp)) | both lists |

**Where a restriction cannot be enforced, tools stay more permissive than the profile.** The
server is still written and the plan says so; use `disabled_on` if that is not acceptable.

- The targets listed as `none` above: the server gets no tool restriction.
- `copilot` at project scope (`.mcp.json`): no tool restriction.
- `claude-code` and `roo` have no allow list: every tool not denied stays available.
- `claude-code` with a server name containing `__` or ending in `_`: no tool restriction.
- A deny glob on `hermes` with no allow list, on Hermes up to v2026.7.20: it is matched literally,
  so nothing is denied. The plan says so.
- A deny glob on `codex`, `gemini-cli`, `antigravity` or `roo` (on `claude-code`, a deny entry
  with `?`, `(` or `)`): the tools it matches are not denied. A lone `*` is the exception on the
  first three, as in the table.
- `copilot` with `tools_deny` and no allow list in the profile or the entry (or one of `*`): the
  tools are not denied, unless `tools_deny` has `*`, which is written as `[]` (no tools). An
  entry's own list has the denied tools taken out; with `--no-overwrite` it is kept as it is.
- An allow list of globs only, on `codex`, `gemini-cli`, `antigravity` or `copilot`: it is not
  written (with `*` in `tools_deny`, `[]` is).
- `antigravity` with every allowed tool also denied, or with `enabledTools: []`: its docs don't
  say which list wins or what an empty one does, so tools may stay more permissive.

Where only some `tools_allow` entries are globs, the exact names are written (fewer tools than
asked).

Tools already denied in an entry stay denied. An allow list in the profile replaces the entry's,
and the plan says so when that adds a tool (adding to an empty list, which kitbag reads as no
tools, counts). Removing a list from the profile does not remove it from a tool; edit the tool's
file for that. `capture` reads the keys back. `capture --force` into an existing profile keeps
its denied tools, and keeps its allow list when none was captured or the captured one differs
only by what the tool cannot hold (a glob, a denied tool taken out); any other difference, such
as a tool you removed, replaces it.

The switch each tool has, from its own documentation (the entry stays and is marked, the
plan lists it under "MCP servers turned off", and `status` reads it as in sync):

| Tool | Where the server is turned off |
| --- | --- |
| Codex, Grok Build | `enabled = false` on the `[mcp_servers.<name>]` table |
| opencode | `disabled: true` on the entry (opencode 2); `enabled: false` in opencode 1's layout |
| Cline, Roo Code, Antigravity | `disabled: true` on the entry |
| Zed, Hermes Agent | `enabled: false` on the entry |
| Claude Code, in a project | the name in `disabledMcpjsonServers` of `.claude/settings.local.json` ("Reject specific servers from a project's `.mcp.json`"); the entry stays in `.mcp.json` |
| Gemini CLI, user scope | the name in `mcp.excluded` of `~/.gemini/settings.json`; Gemini's docs list no `disabled` key on a server entry |
| GitHub Copilot CLI, user scope | the name in `disabledMcpServers` of `$COPILOT_HOME/settings.json` ("configured but not started") |

A name kitbag puts in one of those lists is taken out again when the server is enabled, and only
if kitbag's record says it put it there: a name you listed yourself stays. Capture reads the
same switches back, so a server off in some tools and on in others comes back with a
`disabled_on` naming those tools, and one that every tool that has it keeps off with
`disabled = true`. The other tools have no documented switch kitbag can write, so the entry is
removed as before: Claude Code at user scope (its `/mcp` toggle is kept per project in
`~/.claude.json`), Gemini CLI and Copilot at project scope (the settings file there is the one a
team shares), Cursor, Claude Desktop, Windsurf, Continue and Amp. Gemini CLI also keeps its own
state in `~/.gemini/mcp-server-enablement.json`, whose format its docs don't give, so kitbag
doesn't write it.

**Per-tool rules, commands, skills and agents.** The same `targets` / `disabled_on` (and the
older `only` / `except`, with the same rules and warnings) work on a rule, command, skill or
agent. They are frontmatter keys in the item's markdown file: `rules/<name>.md`,
`commands/<name>.md`, `agents/<name>.md` and the `SKILL.md` of a skill. The list is YAML, or
comma-separated names in a string. kitbag reads them when it loads the profile and does not
pass them on: the files it writes into a tool carry no `targets` / `disabled_on`. Items without
them are written as before.

```markdown
---
description: Deploy to staging
disabled_on: [codex]       # every tool but Codex; or: targets: [claude-code]
allowed-tools: Bash(make deploy:*)
---

Run `make deploy` ...
```

An item not enabled for a tool is not written to it, and the plan says so (`command 'deploy'
skipped on codex: disabled in profile (listed in 'disabled_on')`). A rule that a tool takes
folded into its instructions file (Codex, Gemini CLI, ...) is left out of that block. If kitbag
wrote the item's file to a tool earlier and the profile now disables it there, apply removes it,
with a backup, so `kitbag undo` puts it back, under the same conditions as for MCP servers:
`applied-files.json` in the state directory must show that an apply of the same profile (the
same name and source) wrote that file, and it must be unchanged since (a skill: every file the
apply wrote, with its folder removed once empty, and files you added to it left). An item you
added by hand, one another profile wrote, or one you edited stays, and the plan says why. From a
git source the removal is listed in the plan like any change. `kitbag status` shows an item
disabled for a tool that is still in it (`apply removes it` or `apply leaves it`).
`capture --force` keeps the `targets` / `disabled_on` of the items it captures again, and keeps
the profile's items with them that it found in no tool; `--prune` drops those.

**Turning an item off or on from the command line.** `kitbag disable` and `kitbag enable` edit
that `targets` / `disabled_on` for you, in a profile directory on this machine (not a git source:
copy it first), and apply nothing; run `kitbag apply` afterwards.

```sh
kitbag disable github --on codex ~/dotagents      # MCP server 'github' off on Codex only
kitbag disable skill:review --on cursor,codex     # prefix when a name is used twice
kitbag enable github --on codex ~/dotagents       # on again there
kitbag disable deploy                             # off on every tool (profile: the current directory)
kitbag enable deploy                              # on everywhere again
```

The item is an MCP server, rule, command, skill, agent or output style; a name that is more than one of them
needs `mcp:`, `rule:`, `command:`, `skill:`, `agent:` or `output-style:` in front, and an unknown name or tool is
an error (`claude` is read as `claude-code`). Without `--on` an item is turned off on every
tool, written as a `disabled_on` naming each one (a tool added by a later kitbag is not in it);
enabling clears the list. Comments and everything else in the file stay as they are, `only` /
`except` are rewritten as `targets` / `disabled_on`, and the result is checked before the file is
replaced. Hooks have no per-tool setting and are not handled. When you run `kitbag apply`
afterwards, a server you turned off for a tool that has its own switch is kept there and
switched off (see the table above) instead of removed; enabling it again switches it back on.
Rules, commands, skills, agents and output styles have no documented switch, so their files are removed.

**Env references.** `${NAME}` takes its value from the environment. `${NAME:-fallback}`
falls back to a non-secret default (it is written to disk wherever the variable is unset, so
`doctor` and `apply` flag a fallback that looks like a secret). References work in `command`, `args`, `env`, `cwd`, `url`
and `headers`.

**Settings allow-list.** A profile may come from someone else's repository, so only settings
with a bounded effect are applied. Anything else is dropped with a warning:

| Target | Allowed keys |
|---|---|
| `claude-code` | `model`, `effortLevel`, `permissions`, `outputStyle`, `alwaysThinkingEnabled`, `includeCoAuthoredBy`, `cleanupPeriodDays` |
| `codex` | `model`, `model_reasoning_effort`, `model_reasoning_summary`, `model_verbosity`, `approval_policy`, `sandbox_mode`, `web_search`, `file_opener` |
| `gemini-cli` | `model`, `ui` |
| `hermes` | `display`, of which only `personality` is written |
| `cursor` | the Cursor Agent CLI's `~/.cursor/cli-config.json`, user scope only: `approvalMode`, `permissions` (`allow`, `deny`), `editor` (`vimMode`), `notifications`, `hints`, `rewind`, `suggestNextPrompt`, `display`, `attribution` |
| `copilot` | Copilot CLI's `~/.copilot/settings.json` (`$COPILOT_HOME`), user scope only: `model`, `effortLevel`, `defaultMode`, `defaultPermissionMode`, `allowedUrls`, `deniedUrls`, `permissions` (only `disableBypassPermissionsMode`), `theme`, `banner`, `beep`, `beepOnSchedule`, `editorMode`, `includeCoAuthoredBy`, `renderMarkdown`, `showReasoning`, `showTimestamps`, `showTipsOnStartup`, `transcriptView`, `screenReader`, `scrollbar`, `sidebar`, `streamerMode` |
| `opencode` | `opencode.json`: `model`, `default_agent`, `permissions` (opencode 2's list of `{action, resource, effect}` rules). Also opencode 2's global `cli.json` (`~/.config/opencode/cli.json`, `$XDG_CONFIG_HOME/opencode/cli.json`), user scope only, in the same `[settings.opencode]` table (the names don't collide; each key goes to its own file): `theme` (`name`, `mode`), `animations`, `cursor`, `mouse`, `scroll`, `prompt`, `session`, `tabs`, `diffs`, `attention` (not `sounds`), `highlights`, `terminal`, `mini`, each cut down to the documented keys with values checked against the documented values and ranges |
| `zed` | `agent`, user scope only, of which only `default_model`, `default_profile`, `tool_permissions`, `single_file_review`, `notify_when_agent_waiting`, `play_sound_when_agent_done`, `expand_edit_card`, `expand_terminal_card`, `thinking_display`, `use_modifier_to_send` and `show_turn_stats` are kept |
| `amp` | user scope only: `amp.showCosts`, `amp.notifications.enabled`, `amp.terminal.copyOnSelect`, `amp.terminal.detailsExpandedByDefault`, `amp.thread.autoArchiveOnQuit`, `amp.git.commit.ampThread.enabled`, `amp.git.commit.coauthor.enabled`, `amp.tools.disable` |
| every other target | none yet |

The new rows follow each tool's own docs (checked 2026-11-27): Cursor's CLI configuration and
permissions pages, Copilot CLI's configuration-directory reference, opencode's config and
permissions pages, Zed's all-settings and tool-permissions pages, and Amp's settings page. Where
the docs give a key a shape or values kitbag can't check (Cursor's `model` object, `sandbox`;
Amp's `amp.updates.mode`) or the key reaches a provider, proxy, hook or command
(`apiKeyHelper`-style keys, `amp.url`, `amp.proxy`, Copilot's `proxyUrl`, `statusLine.command`,
`hooks`, `sandbox`, Zed's `terminal_init_command`, `language_models` and `profiles`), it is not
carried. Gaps, on purpose: Cursor's docs name no `settings.json` path or agent keys for the
*editor*, and the editor keeps some settings in a `state.vscdb` database with no documented
layout, so kitbag never reads or writes either. opencode's theme and terminal settings are in
opencode 2's `cli.json` is carried at user scope (there is no project file), without `plugins`, `keybinds`, `leader`, `experimental`, `debug` and `attention.sounds` (file paths); other keys already in the file are left alone, and a file kitbag creates gets `$schema` `https://opencode.ai/v2/cli.json`. `session.permissions = autoaccept` accepts every permission request, so it is warned about and withheld from a git source unless `--allow-risky-settings` or `--trust-source` (docs read 2026-11-28). Amp's docs name no model setting. Copilot's, Zed's
and Amp's project-level files are not written, since their docs don't say these keys apply
there. Cursor's CLI file is created with `"version": 1` when it doesn't exist (its docs say the
CLI repairs missing fields) and follows `CURSOR_CONFIG_DIR`, then `XDG_CONFIG_HOME/cursor` on
Linux, as those docs describe. For opencode, rules from a profile go in front of the rules the
file already has, because the last matching rule wins and your own rules should keep the last
word; a file in opencode 1's layout (a `permission` object) gets no `permissions`.

`env` blocks, `apiKeyHelper`, provider endpoints and similar keys are never carried. Hooks
are not a setting: they have their own opt-in path (see [Hooks](hooks.md#hooks-hooks-in-kitbagtoml-and-hooks)).
Anything that lets agents act without asking gets an explicit warning in the plan. That
covers `permissions.defaultMode = bypassPermissions` (and `acceptEdits`, `dontAsk`, `auto`),
`permissions.additionalDirectories`, allow rules (broad ones such as `Bash(*)` or
`Bash(rm -rf *)` are named), `approval_policy = never` and `sandbox_mode = danger-full-access`.
For the newer targets it also covers Cursor's `approvalMode = unrestricted` (or `auto-review`) and
`permissions.allow` entries, Copilot's `defaultPermissionMode = assisted` or `allow-all`,
`defaultMode = autopilot` and `allowedUrls`, opencode's `allow` rules, and Zed's
`tool_permissions` that allow (`default = "allow"`, or any `always_allow` pattern).
It also covers commands and skills whose frontmatter pre-approves tools (`allowed-tools`) or
defines `hooks`, and commands and skills that run shell snippets (``!`cmd` `` in Claude Code,
`!{cmd}` in Gemini CLI commands), and custom agents and subagents that do any of these, start
MCP servers of their own (`mcp-servers`, `mcpServers`) or set a `permissionMode` that never
asks (`acceptEdits`, `auto`, `dontAsk`, `bypassPermissions`).

**From a git source, the riskiest settings are dropped** unless you pass
`--allow-risky-settings` (or its alias `--trust-source`): permissive `defaultMode`s,
`additionalDirectories`, every `permissions.allow` rule, `approval_policy = never` and
`sandbox_mode = danger-full-access`, and the same newer ones: Cursor's `approvalMode` and
`permissions.allow`, Copilot's `defaultPermissionMode`, `defaultMode = autopilot` and
`allowedUrls`, opencode's `allow` rules and Zed's allowing `tool_permissions`. `ask` and `deny`
rules still apply, since they restrict.
The plan lists everything it left out. Profiles in a local directory apply them as written,
with the warning above.

**From a git source, MCP servers are opt-in.** A stdio server is a command that runs on your
machine whenever the tool starts, so servers that a git profile would add, or change, are not
applied by default. The plan lists each one under "MCP servers not applied (from a git
source)" with its command and arguments (or URL) and the names of its env vars and headers.
Pass `--allow-git-mcp docs,search` (repeatable) to apply the ones you name, `--allow-git-mcp`
with no value for all of them (a value that looks like a path or URL, or names a directory
with a `kitbag.toml` or a plugin's `rules/`, is taken as the source, so `--allow-git-mcp github:me/profile` works;
write `--allow-git-mcp=NAME` to be explicit), or `--trust-source`, which implies it. Servers already
in place with the same definition are left as they are and aren't listed; servers from a local
directory apply as written. From a git source, commands and skills that run shell snippets are
skipped, `hooks` and `allowed-tools` are removed from the frontmatter of the rest, custom
agents with `hooks`, `allowed-tools`, `mcp-servers` / `mcpServers`, a permissive `permissionMode` or a shell snippet are skipped whole, and
skill scripts are not made executable, unless you pass the same flag. The warning for local profiles
names broad rules, judged case-insensitively and ignoring extra whitespace: bare tools (`Bash`, `Write`), any command (`Bash(*:*)`), the whole file system
(`Read(//**)`, `Edit(~/**)`), shells, interpreters, package runners and containers with open
arguments (`Bash(npx:*)`, `Bash(docker run:*)`), and piping into a shell (`… | sh`).

### MCP OAuth: `[mcp_servers.<name>.oauth]`

A remote server that needs a pre-registered OAuth client can carry the client's *configuration*,
so the server is ready to sign in on the tool you apply to:

```toml
[mcp_servers.linear]
url = "https://mcp.example.com/mcp"

[mcp_servers.linear.oauth]
client_id = "your-client-id"
client_secret = "${LINEAR_CLIENT_SECRET}"   # an env reference only, never the value
scopes = ["read", "write"]
callback_port = 8080
```

Other keys: `enabled` (`false` for a server that doesn't use OAuth, such as one with a header
credential; `true` marks one that does), `redirect_uri`, `auth_server_metadata_url`,
`authorization_url`, `token_url`, `issuer` and `resource`. Each is written under the tool's own
name and only where the tool's official docs name a key (read 2026-11-27):

| Tool | Written | Sign in with |
|---|---|---|
| `claude-code` | `oauth.clientId`, `callbackPort`, `scopes` (one space-separated string), `authServerMetadataUrl`. Its docs keep the client secret in the keychain or a credentials file, "not in your config", so none is written | `/mcp`, or `claude mcp login <name>` |
| `gemini-cli` | `oauth.enabled`, `clientId`, `clientSecret`, `authorizationUrl`, `issuer`, `tokenUrl`, `scopes`, `redirectUri` (`tokenParamName`, `audiences` and the other keys on the entry are left as they are) | `/mcp auth <name>` |
| `opencode` | `oauth.client_id`, `client_secret` (as `{env:NAME}`), `scope` (space-separated), `callback_port`, `redirect_uri`, `auth_server_metadata_url`, or `oauth: false` | `opencode mcp auth <name>` (or `/mcps`) |
| `codex` | `oauth.client_id`, `oauth.callback_port`, `scopes`, `oauth_resource`. `oauth.client_secret` is "stored in configuration" as plain text and no env reference is documented, so none is written | `codex mcp login <name>` |
| `cursor` | `auth.CLIENT_ID`, `auth.CLIENT_SECRET` (as `${env:NAME}`); the docs don't say what type `scopes` has, so they are not written | none named in the docs |
| `hermes` | `auth: oauth`, `oauth.client_id`, `client_secret` (`${VAR}`), `redirect_uri`; its `redirect_host`, `redirect_port`, `timeout` and `flow` are left as they are | `hermes mcp login <name>` |

Capture reads the same keys from each tool's own server entry, and only there: no keychain, no
token file, no credentials store is opened. Two tools that each name some of a server's OAuth
settings make one server with both sets.

**What is never carried in the profile.** Access tokens, refresh tokens, expiry times, and the
files and keychain items that hold them are never in `kitbag.toml`, never in git, never printed,
and kitbag never starts a sign-in. Only Gemini CLI's documented token file can travel, encrypted
and opt-in (see [MCP OAuth tokens in the secrets bundle](#mcp-oauth-tokens-in-the-secrets-bundle));
the others (`$CODEX_HOME/.credentials.json`, Hermes's `auth.json` and `mcp-tokens/`, opencode's
database, Amp's and Claude Code's stored sign-ins, any keychain) are not read. A client secret is a
credential: it is carried only as an env reference (`${VAR}`, or the tool's own `{env:VAR}` /
`${env:VAR}` spelling, which capture turns back into `${VAR}`). A literal secret found in a
tool's config is left out of the profile with a warning that says so (never what it was), and a
literal in a `kitbag.toml` is refused. Where the tool has no documented place for the secret, it
isn't written there at all, and the plan says so.

**A different URL, a different server.** OAuth settings are written to an entry only if it is new
or still connects to the same URL. An entry that now points somewhere else loses the old
entry's OAuth settings (as before) and does not get the profile's either; the plan warns, and you
sign in again.

**Sign-in checklist.** After the plan and again after an apply, kitbag lists the servers that
still need a sign-in on each tool, with that tool's own command: servers whose profile has
OAuth settings (or `auth: oauth` from Hermes), and, on opencode, remote servers with no header
credentials, which its docs say use OAuth unless `oauth` is `false`. Local servers and
`oauth.enabled = false` servers are never listed, and neither is every HTTP server. Signing in
is yours to do; across tools, sign in again.

**Documented skips (2026-11-27).** GitHub Copilot's MCP docs don't name `oauthClientId`,
`oauthScopes`, `oauthPublicClient` or `oauthGrantType`, so those stay unread, as before. Zed
documents an in-app sign-in prompt and no keys. Amp's `amp.mcpServers` has no `oauth` keys (its
docs show only `amp mcp oauth login` flags, whose use needs `--server-url` and more), so its
existing `oauth` object is kept while the URL is unchanged, as before, and nothing is captured
or listed. Claude Desktop's docs name none. A *literal* `client_secret` that capture leaves out
of the profile is carried in `secrets.age` when you pass `--include secrets` (see item 6 of
[Secrets: the security model](secrets.md#secrets-the-security-model)).

#### MCP OAuth tokens in the secrets bundle

A signed-in Gemini CLI session can move to another machine with the same opt-in flags as other
secrets: `kitbag capture --include secrets` and `kitbag apply --secrets-from`. There is no other
flag, and a bare capture never reads a token file.

- **What.** Gemini CLI's MCP docs say tokens are "stored securely in
  `~/.gemini/mcp-oauth-tokens.json`", refreshed when expired and validated before each
  connection (read 2026-11-27). The docs give the path, not the layout, so kitbag carries the
  file's bytes as they are, inside `secrets.age` only, tagged with the tool (`gemini-cli`) and the
  names and URLs of the remote servers in Gemini CLI's config at capture. It never parses, merges,
  validates or refreshes the tokens; Gemini CLI does that. Capture reads it only when you capture
  from `gemini-cli`.
- **Same tool only.** On apply the store is written only to `~/.gemini/mcp-oauth-tokens.json`,
  and only when `gemini-cli` is among the targets. `--to cursor` (or any other tool) never writes
  it and never copies it into another tool's files: sign in there.
- **A changed URL means a new sign-in.** If a server recorded with the store now has another
  URL, in the profile or in Gemini CLI's own `settings.json`, the store is not written; the plan
  says which server moved and lists `/mcp auth <name>` for its servers.
- **No clobbering.** The file is written only if it is missing or empty, `0600` on Unix (on
  Windows it keeps the access of the folder it is in, like `secrets.age`). An existing, non-empty
  token file is left as it is, since no documented layout says how to merge one; the plan says so
  and lists the servers to sign in to.
- **Not in undo, plan, diff or logs.** The file is written after the other files and outside
  the undo transaction, so no token is in the plan, the diff, the output or the state directory.
  The plan names only the tool and the path. **`kitbag undo` does not remove or revert it:** sign
  out in Gemini CLI, or delete the file. `kitbag diff` opens the bundle only with
  `--secrets-from` and never writes the token file; `kitbag inspect` never opens it.
- **`kitbag secrets list`** names the store (`gemini-cli MCP OAuth tokens
  (~/.gemini/mcp-oauth-tokens.json)`), never its content.
- **Never from git; on a `--remote` host only from a bundle opened there.** As for every bundle,
  `--secrets-from` is refused for a git source and with `--remote`; with `--remote-secrets-from`
  the host's kitbag opens a bundle on the host and writes the token file there (see
  [Applying on a remote host over SSH](remote.md#applying-on-a-remote-host-over-ssh)).
- A bundle with a token store is format 2; one without is still written as format 1, and both
  open.

**Skipped on purpose (official docs checked 2026-11-27); sign in again with the checklist:**
Codex's config reference names `mcp_oauth_credentials_store = auto | file | keyring` but no
file path or layout, so its store isn't read (`codex mcp login <name>`). Claude Code's MCP docs
say tokens are "stored securely and refreshed automatically" and name no path; its
`~/.claude/.credentials.json` holds *login* credentials and is never touched (`/mcp` or `claude
mcp login <name>`). opencode keeps credentials in a SQLite database its docs say not to edit
(`opencode mcp auth <name>`). Amp keeps sign-ins on ampcode.com. Cursor, Hermes, Zed, Copilot
and Claude Desktop name no local token file. No OS keychain is read. There is no official
merge schema for an existing Gemini token file, and kitbag does not refresh or validate tokens
(Gemini's docs say it does both). That is the rest of #18.


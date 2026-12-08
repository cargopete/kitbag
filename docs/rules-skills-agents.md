# Rules, commands, skills, agents and output styles

[kitbag docs index](README.md) · [project README](../README.md)

## Rules: `rules/<name>.md`

```markdown
---
description: Rust conventions    # shown to agents that pick rules by description
globs:                           # file-scoped; a list or "a,b" string
  - "**/*.rs"
alwaysApply: false               # optional, see below
---

Rule text in Markdown.
```

| Frontmatter | Meaning | Cursor | Claude Code | Codex / Gemini |
|---|---|---|---|---|
| no globs | always on | `alwaysApply: true` | rule without `paths` | folded section |
| `globs` | when matching files are in play | `globs:` | `paths:` | folded section, labelled with the globs |
| no globs, `alwaysApply: false` | on demand, by description | agent-requested rule | always loaded (noted) | folded section, "use when relevant" |

## Commands: `commands/<name>.md`

```markdown
---
description: Review the staged changes
argument-hint: "[focus area]"
---

Review the staged diff. Focus on: $ARGUMENTS
```

`$ARGUMENTS` is the text after the command. Gemini CLI gets `{{args}}` in a `.toml` command,
Codex gets a custom prompt, and Cursor gets a plain Markdown command. Amp, Antigravity and
Copilot (at user scope) have no commands folder kitbag can write, and their docs migrate
commands into skills, so a command is written as a skill there (`skills/<name>/SKILL.md` with
`name`, `description` and the prompt as the body; Copilot's also carries `argument-hint` and
`disable-model-invocation: true`, as VS Code's prompt-file migration does, so only `/<name>`
runs it). A skill has no arguments template, so the plan notes what is lost (`$ARGUMENTS`,
other frontmatter), and a command named like a skill of the profile is skipped with a warning. Other frontmatter keys,
such as Claude Code's `allowed-tools`, are preserved and passed only to Claude Code.

## Skills: `skills/<name>/`

Standard [Agent Skills](https://agentskills.io): a directory with `SKILL.md` (frontmatter
`name` and `description`) and any scripts or references. Skills are copied as-is, and
`name`/`description` are added for tools that require them.

## Agents: `agents/<name>.md`

Custom agents, carried by the `claude-code`, `copilot`, `opencode`, `cursor`, `gemini-cli`,
`codex` and `antigravity` targets: one agent per file, named after the file. `description` is a field of its own and every other frontmatter key is kept
as it is, whichever tool the agent came from.

```markdown
---
description: Reviews pull requests without editing files
tools: ['read', 'search']
model: GPT-5
---

Review the change for bugs and missing tests. Don't edit files.
```

**Copilot** agents use Copilot's `.agent.md` format, so every key of its
[custom agent file reference](https://code.visualstudio.com/docs/agents/reference/custom-agent-file-reference)
(`name`, `argument-hint`, `tools`, `model`, `handoffs`, `mcp-servers`, `user-invocable` ...)
round-trips.

**Claude Code** subagents are markdown files in `~/.claude/agents/` (or
`$CLAUDE_CONFIG_DIR/agents/`) and `.claude/agents/`, with `name` and `description` frontmatter
and the system prompt as the body; see Claude Code's
[subagent docs](https://code.claude.com/docs/en/sub-agents). Capture reads `*.md` files there,
including sub-folders (`review/security.md` becomes `review-security`; two files that flatten
to one name are an error, as for commands), skips a `README.md` with a note, and keeps all the
frontmatter (`name`, `tools`, `disallowedTools`, `model`, `permissionMode`, `skills`,
`mcpServers`, `hooks`, `color` ...). Claude Code identifies a subagent by its `name` key, not
its file name, so that key is kept; an agent that has none (one captured from Copilot, say)
gets one when written, equal to its name in the profile. Apply writes `<name>.md`, never
Copilot's `.agent.md`.

Keys and values are not translated between tools. `tools` and `model` hold each tool's own
tool names and model ids, so an agent moved between Claude Code and Copilot needs them
checked by hand. Apply notes the keys Claude Code's docs don't list (Copilot's `handoffs`,
`mcp-servers` ...) and the Claude Code keys that Copilot has no counterpart for
(`disallowedTools`, `permissionMode`, `mcpServers` ...), and writes them as they are. Other
targets skip agents with a note. A plugin's `agents/` is not read.

**Cursor**, **Gemini CLI**, **Antigravity** and **Codex** each get the file their own docs
describe, and only the keys those docs list; a key a tool doesn't list is left out and the plan
names it. Values are never translated, so `model` and `tools` are written as they are (with a
note) when the tool lists the key and the value has the type its docs give.

| Target | Where | Keys written (besides the body) |
|---|---|---|
| `cursor` | `~/.cursor/agents/<name>.md`, `.cursor/agents/<name>.md` ([docs](https://cursor.com/docs/subagents)) | `name` (only when the agent has one), `description`, `model`, `readonly`, `is_background` |
| `gemini-cli` | `~/.gemini/agents/<name>.md`, `.gemini/agents/<name>.md` ([docs](https://geminicli.com/docs/core/subagents/)) | `name` (a slug: lowercase letters, numbers, `-`, `_`; else the profile name is used), `description` (required), `kind: local`, `tools` (a list), `mcpServers` (a map), `model`, `temperature`, `max_turns`, `timeout_mins` |
| `antigravity` | `~/.gemini/config/agents/<name>.md`, `.agents/agents/<name>.md` ([docs](https://antigravity.google/docs/subagents)); capture also reads `<name>/agent.md` | `name`, `description` (required), `tools` (a list), `mainAgent`, `subagent`, `model` (only `inherit`, `flash` or `pro`), `commandExecutionPolicy` (`off`, `auto`, `eager` or `sandbox`), `mcpServers`, `skills`, `plugins` |
| `codex` | `$CODEX_HOME/agents/<name>.toml`, `.codex/agents/<name>.toml` ([docs](https://developers.openai.com/codex/subagents)) | `name`, `description` (required), `developer_instructions` (the body, required), `model`, `model_reasoning_effort`, `model_reasoning_summary`, `model_verbosity`, `[features]`, `[skills]` |

Codex's agents are TOML, not markdown: capture turns `developer_instructions` into the body, and
a `name` that differs from the file name is kept as a `name` key, since Codex identifies an agent
by that key. An agent that lacks what a tool requires (a description, or for Codex instructions)
is skipped with a warning, not given invented text. Antigravity warns that a `tools` entry it
doesn't know may make the subagent hang, so the plan repeats that whenever `tools` is written.
Cursor also reads `~/.claude/agents/` and `.claude/agents/`; with both tools targeted an agent
lands in both places, and Cursor's own folder is the one kitbag captures for Cursor.

**Targets without agent files.** Re-checked against each tool's official docs on 2026-11-27;
none of these gets agents, and the plan says agents were skipped there:

| Target | What the docs say today | Why it is skipped |
|---|---|---|
| `cline` | The [customization overview](https://docs.cline.bot/customization/overview) lists `agents/` ("Global agent definitions" under `~/.cline/`, "Project agent definitions" under `.cline/`) and nothing else; the [subagents](https://docs.cline.bot/features/subagents), [agent teams](https://docs.cline.bot/cli/agent-teams) and SDK agent pages describe no definition file | folder named, file format and frontmatter not documented |
| `grok-build` | [docs.x.ai subagents](https://docs.x.ai/build/features/subagents): "Add or override types under `.grok/agents/` or `~/.grok/agents/`"; the settings reference only has `[subagents]` switches and per-type model routing | folder named, no format on docs.x.ai (the format appears only in the `xai-org/grok-build` repo guide, which kitbag does not treat as official) |
| `amp` | [Modes & Models](https://ampcode.com/docs/models-and-subagents): "Plugins can define custom agents and custom subagents" | custom agents are plugins, not files (#12) |
| `continue` | `.continue/agents/*.md` are the local agents `cn check --agent` and CI runs ("Local agents — markdown files in `.continue/agents/*.md`", each one a check that reviews your diff); the docs never call them subagents | check files, not subagents |
| `roo` | [Custom modes](https://roocodeinc.github.io/Roo-Code/features/custom-modes): `custom_modes.yaml` and `.roomodes`; "agent" and "subagent" do not appear | modes are not documented as agents |
| `zed` | [Agent profiles](https://zed.dev/docs/ai/agent-profiles): "Profiles are stored under `agent.profiles` in your settings"; subagents only get `agent.subagent_model` | no agent files |
| `windsurf` | The [Cascade docs](https://docs.devin.ai/desktop/cascade/cascade) cover workflows and skills, no agent definitions | no agent files |
| `hermes` | [Delegation](https://hermes-agent.nousresearch.com/docs/user-guide/features/delegation): subagents are set in the `delegation:` block of `config.yaml` and per `delegate_task` call | no agent files |
| `claude-desktop` | no official Claude Desktop page documents agent files; subagent files are documented for Claude Code (`~/.claude/agents/`) only | no agent files |

Kitbag writes no Devin folders (`.devin/`, `~/.config/devin/`). If one of these tools later
documents an agent file with a format, it can be added with the same helpers as the four above.

Apply is additive and undo removes only the files kitbag wrote. From a git source, an agent with
`hooks`, `allowed-tools`, `mcp-servers` or `mcpServers` (servers it starts itself), a
`permissionMode` that acts without asking (`acceptEdits`, `auto`, `dontAsk`,
`bypassPermissions`), an Antigravity `commandExecutionPolicy` of `auto` or `eager`, or a shell
snippet is skipped unless you pass `--trust-source`. A plain
`tools` list only narrows what an agent may use, so it doesn't count. The plan warns about
such agents in a local profile.

## Output styles: `output-styles/<name>.md`

Output styles set Claude's role, tone and response format for a whole session. **Claude Code**
has them as a file, and **Hermes Agent** has the comparable personalities (see below); no other
target is written. Claude Code's
[output styles page](https://code.claude.com/docs/en/output-styles) (checked 2026-11-27) says
a custom style is "a Markdown file: frontmatter for metadata, then the instructions for
Claude", saved at one of three levels: user `~/.claude/output-styles`, project
`.claude/output-styles`, and managed policy (`.claude/output-styles` inside the managed
settings directory, which kitbag never writes). The file name is the style's name unless `name`
is set in the frontmatter, and all frontmatter fields are optional: `name`, `description`,
`keep-coding-instructions` (default `false`) and `force-for-plugin` (plugin styles only).

```markdown
---
name: Diagrams first
description: Lead every explanation with a diagram
keep-coding-instructions: true
---

When explaining code, start with a Mermaid diagram, then explain in prose.
```

Capture reads `*.md` files in the folder itself (the docs name no subfolders, so a nested
file is skipped with a note), skips a `README.md`, and keeps `description` and every other
frontmatter key as it is. A file name with characters kitbag's names don't allow (a space) is
flattened (`My style.md` becomes `My-style.md`) and gets `name: My style` so Claude Code still
calls the style what it did. Apply writes `<name>.md` to `~/.claude/output-styles/`
(`$CLAUDE_CONFIG_DIR/output-styles/`) or the project's `.claude/output-styles/`.

The `outputStyle` setting (`~/.claude/settings.json` or the project's `.claude/settings.json`)
is carried in `[settings.claude-code]` like the other settings, whatever it names: a
built-in style (`Proactive`, `Concise`, `Explanatory`, `Learning`, `default`), a style in the
profile, or one kitbag has no file for (a plugin's or a managed one), which is kept with a
note, since Claude Code falls back to its default style when it can't find the name. The
value is case-sensitive in Claude Code.

`/output-style` and the `/config` menu save the choice somewhere else: the project's
`.claude/settings.local.json` ([output styles](https://code.claude.com/docs/en/output-styles) and
[settings](https://code.claude.com/docs/en/settings), checked 2026-11-27). kitbag does not read or write
the choice there, because the settings page defines that file as the "Project local" scope,
"You, in this one project only", for "Personal overrides for one project", which Claude Code
keeps out of git itself (it adds `**/.claude/settings.local.json` to your global git excludes
the first time it writes the file; one made by hand needs your own `.gitignore` entry), and
places at the repository root, in a worktree at the main checkout's root, and beside
`settings.json` outside git, on Windows or when the root isn't yours. Carrying it would turn
one project's personal override into a default for every project (the profile's setting also
applies at user scope) or write a personal file into a place kitbag cannot tell, and kitbag does
not touch your git excludes. A capture of a project that has `outputStyle` there says so and
takes the value in `settings.json`; an apply never changes the local file, whose value still
wins over the one kitbag writes (local settings sit above shared project settings). To carry a
style you picked with `/output-style`, put the same name in `outputStyle` of `settings.json`.
Nothing else remains on #15: the local file is not carried, on purpose.
(The one other key kitbag writes in that file is `disabledMcpjsonServers`, the documented way to
reject a server of a project's `.mcp.json`.) The managed-policy folder and a plugin's
`output-styles/` are never read or written either: the first belongs to your administrator and the
second to the plugin.

Apply is additive and undo removes only the files and keys kitbag wrote. The style text is a
prompt sent with every request, so `kitbag diff` shows it in full, including for a git
source; capture redacts secrets in it and `kitbag doctor` flags any left in a profile. A
style has no way to run commands, so a git source's styles are not held back (review them
anyway: they steer everything Claude says). `targets` / `disabled_on` in the frontmatter work as
for the other items, and `kitbag disable output-style:<name>` sets them.

**Hermes Agent** (user scope only) has personalities: named pieces of prompt text that
`/personality <name>` adds to the system prompt. Hermes's
[personality page](https://hermes-agent.nousresearch.com/docs/user-guide/features/personality)
(checked 2026-11-27) says custom ones go in `config.yaml` under `agent.personalities`, each name
mapped to a string (its example writes it as a `>` block scalar), that "a top-level
`personalities:` block works too; `agent.personalities` wins if the same name appears in both",
and that the choice is "stored as a name in `display.personality`". Capture reads both blocks
(`agent.personalities` wins) into `output-styles/<name>.md`, the body being the personality's
text; a value that is not text, or a name that can't be a file name, is skipped with a note.
Apply writes `agent.personalities.<name>` in `config.yaml`, editing the file in place: your
other keys, comments and personalities stay, a multi-line text is written as a `|` block
scalar, and a name Hermes already has with other text is replaced unless `--no-overwrite`
(the same text, even in the top-level block, is up to date). A personality has no description
or other keys, so only the style's text is written, and the plan says when a description or
`keep-coding-instructions` was left out. Disabling a style for Hermes (`targets` /
`disabled_on`) takes out an entry kitbag added and leaves one you changed or added. A style
captured from Claude Code reaches Hermes, and a personality captured from Hermes reaches
Claude Code, as it does for any target that carries styles; use `targets` / `disabled_on` to
keep one on one tool. The picked name is carried as `[settings.hermes.display]` `personality`
(only that key of `display`; `none`, `default` and `neutral`, which mean no personality, are
not carried, and a name that is neither one of Hermes's fourteen built-ins nor in the file is kept
with a note), and written to `display.personality`. The text is prompt text, so `kitbag diff`
shows it in full, including for a git source, and capture redacts secrets in it. If
`agent`, `personalities` or `display` is written in a form kitbag can't edit in place (a flow
mapping), the plan says so and leaves the file alone.

`SOUL.md` is **not** a personality here: the docs call it Hermes's single identity file (the
first slot of the system prompt, a durable tone and identity for the whole install) and name no
named personalities in it. kitbag keeps writing the instructions in a managed block there and
reading only that block; the persona text around it is neither captured nor changed.

Not written, with the docs checked 2026-11-27: **Grok Build** names `.grok/personas/*.toml`,
`~/.grok/personas/*.toml` and a `[subagents.personas]` table, "behavioral overlays only (tone,
focus, contracts)" ([subagents](https://docs.x.ai/build/features/subagents)), but its pages
(subagents, settings and the settings reference) give no key or example for a persona, so
there is no format to write; **Codex**'s `personality` is documented as a "Deprecated
compatibility setting" that no longer changes the style (`friendly` / `pragmatic`), and
`features.personality` is ignored; **Gemini CLI**'s `GEMINI_SYSTEM_MD` replaces the whole
built-in system prompt (and `output.format` is `text` or `json`), not a style file; **Roo
Code**'s custom modes also set tool access, so they are agents, not styles. The other
targets' docs describe only ordinary rules or instructions files. No style text is folded
into instructions files behind a flag (the optional idea in the issue is not done).


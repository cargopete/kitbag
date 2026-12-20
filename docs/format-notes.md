# Format notes and known limitations

[kitbag docs index](README.md) · [project README](../README.md)

## Format notes and known limitations

- **Cursor's editor settings** have no documented file: its docs name no `settings.json` path or agent/model keys, and some are kept in a `state.vscdb` database with no documented layout, so kitbag leaves both alone. Only the Agent CLI's `cli-config.json` is carried (see the settings allow-list).
- **Cursor user rules** live in Cursor's settings UI, not in files, so kitbag can't write or read
  them at user scope. It says so in the plan. At project scope, rules go to `.cursor/rules/*.mdc`
  and instructions to `AGENTS.md`.
- **User-level Cursor commands** (`~/.cursor/commands`) are written as documented by the
  community. Some Cursor versions have been reported not to load them.
- **Codex custom prompts** are written for commands at user scope only. Codex now favours skills,
  and kitbag notes this. Codex loads `.codex/config.toml` only in trusted projects and reads the
  first 32 KiB of `AGENTS.md` by default. kitbag warns about both.
- **Commands not carried, by design** (official docs re-read 2026-11-27; the Commands column says `-` or `user`
  for these, and nothing here is left to write, so the commands work in #16 is complete).
  Hermes Agent ([skills](https://hermes-agent.nousresearch.com/docs/user-guide/features/skills)):
  "Every installed skill is automatically available as a slash command", and the only way to
  make a skill from something you already have is `/learn`; no commands folder and no mapping
  from commands or prompt files to skills. Its `quick_commands` in `config.yaml` map a slash
  command to a shell command or another slash command and, in its docs' words, "string-only
  prompt shortcuts are not supported". Skills are already carried, but profile `commands/` are
  not rewritten as Hermes skills, since no mapping is documented (Amp, Antigravity and Copilot's
  user scope are the ones whose docs describe one). Codex
  ([custom prompts](https://learn.chatgpt.com/docs/custom-prompts), formerly
  developers.openai.com/codex/custom-prompts): "Custom prompts are deprecated. Use skills for
  reusable instructions"; prompts live in `~/.codex/prompts` (top-level Markdown files only) and
  are "not shared through your repository", so there is no project path, and no migration to
  skills is described; the user path stays written. Claude Desktop (the chat app) has no
  standalone commands folder: the [Desktop app docs](https://code.claude.com/docs/en/desktop)
  list slash commands as built-ins, skills and plugin skills only, and official docs
  (claude.com/docs/third-party/claude-desktop/extensions) place slash-command definitions in a
  plugin's `commands/` directory (plugins are #12; the only plugin folder those docs name is an
  administrator-owned organization directory, which kitbag doesn't write). Copilot's user-level
  prompt files live in VS Code's profile storage, with no path the docs name; user-level commands
  are written as skills instead (see the Copilot note). Continue's
  [prompts guide](https://docs.continue.dev/customize/deep-dives/prompts) and
  [config reference](https://docs.continue.dev/reference) (`invokable: true` in a markdown
  file, `prompts` in `config.yaml`) name no prompts folder, so only the `config.yaml` list is
  written. Zed: its text threads and
  extensions docs have slash commands only from
  an extension (`extension.toml` plus code), not from a file kitbag could write, and the AI
  overview names no commands folder (a user-defined commands directory is only a feature request,
  zed-industries/zed discussion 57943). Antigravity workflows: see its note.
- **Claude Desktop** has no official Linux build. The `~/.config/Claude` path matches community
  builds.
- At project scope, Cursor, Codex and opencode all read `AGENTS.md`. When Cursor is targeted
  with Codex or opencode, Cursor also sees the folded rules section.
- **Antigravity** gets rules as files of their own, `rules/<name>.md` under `~/.gemini/config/` or
  `.agents/`, each with the `trigger` Antigravity requires (it silently discards a rule file
  without one): `always_on` for a rule that applies everywhere, `glob` with `globs` (one
  comma-separated string) for a file-scoped rule, `model_decision` for an on-demand rule with a
  description and `manual` (loaded only when you @-mention it, which the CLI can't do) for one
  without. Capture reads those files back (a file with no valid trigger is skipped with a note) and
  keeps a rule file's version of a rule that is also folded into `GEMINI.md`; a rule that is only
  folded there by another tool is left to that tool's capture. Rule files over 24,000 bytes are
  truncated by Antigravity, and the plan warns. Skills go to `skills/<name>/` in the same two places
  (name and description filled in when missing; `.agents/skills/` is the directory Codex uses at
  project scope, so applying both writes each skill once). Antigravity shares `~/.gemini/` with
  Gemini CLI: it still reads the rules block Gemini CLI folds into `~/.gemini/GEMINI.md`, so when
  both are targets at user scope it sees a rule twice (always on from the block, with its own
  trigger from its file), and the plan says so; the two tools' skills go to different directories
  (`~/.gemini/skills/` for Gemini CLI), which the Antigravity CLI reads both of and the app only
  `~/.gemini/config/skills/`. Workflows (`.agents/workflows/`, Antigravity's older commands) are
  not written: Google has deprecated them in favour of skills, and its docs list two different
  global directories for them (the migration guide scans `global_workflows/` and `workflows/`).
  Its workflows-to-skills migration guide (docs checked 2026-11-27) turns a workflow into
  `skills/<name>/SKILL.md` (the body kept, `name` and `description` in the frontmatter, run as
  `/<name>`), so a profile's commands are written that way, to the skill folders above. Hooks are
  carried (see Hooks) and so are agents (see Agents); plugins aren't. kitbag leaves
  Antigravity's MCP tool approvals (Ask by default) alone.
- **opencode** 2 keeps MCP servers under `mcp.servers` and turns one off with `disabled: true`;
  opencode 1 kept them directly under `mcp` with `enabled: false`, and opencode 2 still reads
  that. kitbag writes the layout a config file already uses (`mcp.servers` for a new one), so a
  file opencode 1 reads stays readable, and capture reads both. In opencode 1's layout a server
  named `servers` or `timeout` would overwrite opencode's own key, so it is skipped with a
  warning; rename it in the profile. opencode reads
  `~/.claude/CLAUDE.md` (or a project's `CLAUDE.md`) only while there is no `AGENTS.md`; the
  plan notes when the `AGENTS.md` kitbag creates takes its place. Files listed under
  `instructions` and `{file:...}` references are not carried, and its tool permissions are left
  alone. opencode has no rule files (its rules are `AGENTS.md`), so profile rules are folded into
  `AGENTS.md` as labelled sections, as for Codex (the block is written once when both are
  targeted), and capture reads them back. Commands are `commands/<name>.md`, skills
  `skills/<name>/SKILL.md` and agents `agents/<name>.md` in `~/.config/opencode/` or
  `.opencode/`; opencode 1's singular `command/`, `skill/` and `agent/` are read, and written to
  when they are the folders that exist. A command keeps `description`, `agent`, `model` and
  `subagent` (`subtask`); an agent keeps the keys opencode documents (`mode`, `model`,
  `permissions` / `permission`, `steps`, `hidden`, `color`, ...) and its body is the system
  prompt. Keys other tools use (`argument-hint`, `allowed-tools`, a `tools` list, `permissionMode`,
  `hooks`, a `model` alias such as `sonnet`) are left out with a note, never translated. Agents
  and commands defined inside `opencode.json` and opencode 1's `mode/` agents are not carried
  (hooks exist only as plugins, see Hooks). Plugins are carried by reference, see
  [opencode plugins](plugins.md#opencode-plugins-by-reference-pluginsopencode). That is everything
  opencode's docs describe for MCP servers, instructions, rules, commands, skills and agents. opencode also reads
  `.claude/skills` and `~/.claude/skills` (and `.agents/skills`, `~/.agents/skills`), so with
  Claude Code targeted too a skill is visible from both folders.
- **Grok Build** also reads Claude Code's files (`CLAUDE.md`, `.claude/rules`, `.claude/skills`,
  `.claude/commands`, `.mcp.json`) and `~/.agents/skills` by default. The plan notes when the
  same instructions would load twice, and that Codex's folded rules in a shared `AGENTS.md` sit
  next to `.grok/rules/`. Commands are Claude Code style markdown; Grok counts positional
  arguments from `$0`, so kitbag warns about commands that use `$1`-style placeholders. Grok
  Build agent definitions (`.grok/agents/`) are not carried: docs.x.ai names the folder but gives
  no file format (see [Agents](rules-skills-agents.md#agents-agentsnamemd)). Personas are not carried either: the docs
  name `personas/*.toml` but no format (see [Output styles](rules-skills-agents.md#output-styles-output-stylesnamemd)).
  Plugins and settings are not carried yet; hooks are (see Hooks).
- **Windsurf** (now also shipped as Devin Desktop) keeps MCP servers in
  `~/.codeium/windsurf/mcp_config.json` and global rules in
  `~/.codeium/windsurf/memories/global_rules.md`; kitbag writes those, and nothing at project
  scope except `AGENTS.md`, since Windsurf's docs describe no project MCP file. Devin Desktop's
  own files (`~/.config/devin/mcp_config.json`, `.devin/`) are not written. A server marked
  `disabled` in the profile is not written (the docs list no such key), though capture reads
  `disabled: true`, and Windsurf-only keys on an entry are kept. SSE servers are skipped, since
  the docs don't say how the file marks one. Windsurf's docs have limited `global_rules.md` to
  6,000 characters, and kitbag warns when the instructions are longer.
  Rules, commands and skills are files of their own. A rule is `.windsurf/rules/<name>.md` with
  a `trigger` in its frontmatter: `always_on`, `glob` with `globs` (several patterns are written
  as one comma-separated string, since the docs show a single one) or, for an on-demand rule,
  `model_decision` with its description. Capture reads those three; a `manual` rule (the profile
  has no such mode), a rule with no `trigger` (the docs don't say when it applies) and a `glob`
  rule with no `globs` are left behind and named in the capture notes, and so are the files in
  `.windsurf/` and in `~/.codeium/windsurf/memories/` and `global_workflows/` that capture does not
  read, and anything under `.devin/`. Commands are Windsurf's workflows, `/<name>`, in
  `~/.codeium/windsurf/global_workflows/` and `.windsurf/workflows/`: the prompt as the body, with
  the description as `description` in frontmatter when the command has one (the docs name a
  description but give no syntax, so that form is unverified), and a warning when a file is over
  the docs' 12,000-character limit. Skills go to `.windsurf/skills/<name>/` (Windsurf's docs call
  it the legacy workspace folder, still read) with their bundled files. Windsurf's docs, now at
  docs.devin.ai, name no user-level rules or skills folder of Windsurf's own, only Devin Desktop's
  `~/.devin/rules/` and `~/.config/devin/skills/`, so rules and skills are not carried at user
  scope. Windsurf has no agent definition files (see [Agents](rules-skills-agents.md#agents-agentsnamemd)), and hooks are not written: Windsurf's hooks page now
  redirects to Devin Desktop's docs (see Hooks, #20).
- **Zed** keeps MCP servers ("context servers") under `context_servers` in `settings.json`, in
  the user config directory and in a project's `.zed/settings.json`; the file may hold comments
  and trailing commas, which are kept, and Zed's own keys on an entry (`timeout`, `oauth`, `source` ...)
  are kept too. A server the profile disables is written with `enabled: false`, and capture reads
  that back. Zed documents no env-reference syntax, so references are resolved when applied
  (`--secrets never` keeps `${VAR}` placeholders, which Zed will not expand); the file is then
  0600, and a secret written to a project's `.zed/settings.json` is warned about, since that
  file is usually committed. SSE servers are skipped; `cwd` is dropped. Servers from a Zed
  extension (no `command` or `url`) and the older layout where `command` is an object are not
  captured, and say so. Zed reads one project instructions file, the first that exists of
  `.rules`, `.cursorrules`, `.windsurfrules`, `.clinerules`, `.github/copilot-instructions.md`,
  `AGENT.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` (Zed's docs, checked 2026-11-27 at
  zed.dev/docs/ai/instructions), so kitbag writes its block there (counting
  `.github/copilot-instructions.md` when Copilot is a target too), and capture reads that file
  only, naming the others it ignores. The Rules Library lives in Zed's own database and is being
  replaced by skills and the personal `AGENTS.md`; kitbag doesn't read or write it, and capture
  says so. Skills are carried (Zed's docs, checked 2026-11-27 at zed.dev/docs/ai/skills): a
  skill is a folder with a `SKILL.md` (`name` and `description`, both required, and optionally
  `disable-model-invocation`) and any files it brings, in `~/.agents/skills/` and a project's
  `.agents/skills/`, the only folders those docs name, so that is where kitbag writes and
  capture reads (other tools' skill folders, `.claude/skills` among them, are not read by Zed
  and not touched). Zed loads only a name of lowercase letters, digits and single hyphens, up to
  64, that matches the folder, so any other skill name is skipped with a warning; a description
  over 1,024 characters is warned about. Zed loads a project's skills only in a trusted
  worktree, asks you before the agent first runs a skill you added, and skips a skill folder
  nested below the skills folder; kitbag leaves all of that to Zed. Amp also writes a project's
  skills to `.agents/skills/`, so applying both leaves one copy, and kitbag warns when a skill
  that declares its own MCP servers (which kitbag leaves out for Amp) would differ between the
  two. Zed's docs name no folder of its own for skills, nor a rules file or a commands folder
  (the Rules Library is the only place they live), so rules and commands are not carried; agents
  (profiles live in `settings.json`, see [Agents](rules-skills-agents.md#agents-agentsnamemd)) and Zed's docs describe no hooks (see Hooks). Settings are carried at user scope, for the `agent` keys in the allow-list above (the rest of `settings.json`, such as `language_models`, is left as it is). The skills path for Windows is
  `%USERPROFILE%\.agents\skills` here, which the docs write as `~/.agents/skills/`. The config directory follows Zed's source (`XDG_CONFIG_HOME` on Linux, `~/.config/zed` on
  macOS); `FLATPAK_XDG_CONFIG_HOME` is not honoured.
- **Hermes Agent** (Nous Research) keeps MCP servers under `mcp_servers` in
  `~/.hermes/config.yaml` (or `$HERMES_HOME/config.yaml`; run kitbag with `HERMES_HOME` set to
  `~/.hermes/profiles/<name>` to use one of its profiles). kitbag edits only the entries it
  writes: the rest of the file, its comments and the servers you added stay as they are, and
  keys Hermes has that kitbag doesn't manage (`timeout`, `auth`, `sampling`, and `tools` apart
  from `include` / `exclude`, see "MCP tool allow and deny lists") are
  kept while the entry runs the same command or URL. A server marked `disabled` is written with
  `enabled: false`, and SSE servers with `transport: sse`. If `mcp_servers` is written in a form
  that can't be edited in place (a flow mapping with entries, an alias), the plan says so and
  leaves the file alone. Hermes documents no project MCP file, so none is written at project
  scope. Instructions go in a managed block in `SOUL.md`, next to what is already there (Hermes
  documents it as its identity file; it has no global AGENTS.md). Capture reads only that
  block, never the persona text around it (a fresh install seeds one), so it doesn't end up in
  the other tools' instructions, and says so; in a project, to `.hermes.md` or `HERMES.md` if there is
  one, since Hermes loads that before `AGENTS.md`, otherwise to `AGENTS.md`, with a warning when
  an `AGENTS.override.md` would shadow it. `.env`, `auth.json` and `mcp-tokens/` are never read
  or written (capture warns when it finds them), and Hermes's sessions, profiles and
  skill bundles are not carried, and its memories only with `--include memory` (capture says which of the others it found and left). Skills
  (docs: hermes-agent.nousresearch.com/docs/user-guide/features/skills, checked 2026-11-27)
  go to `$HERMES_HOME/skills/<name>/` ("the primary directory and source of truth") and, in a
  project, to `.hermes/skills/<name>/`, Hermes's own project folder, never to `.agents/skills/`,
  which Amp and Zed write to (the plan notes a skill of the same name there, since Hermes then
  refuses both). Hermes finds skills at any depth and groups them in category folders
  (`skills/mlops/axolotl/`), so capture looks in those too, and apply updates a skill where it
  already is and otherwise writes it directly in `skills/`. The skills Hermes put there itself,
  named in `skills/.bundled_manifest` or in the `installed` list of `skills/.hub/lock.json`, are
  not captured and not overwritten (a profile skill of the same name is skipped with a warning).
  Hermes loads project skills only after you run `hermes skills trust` in the repository, and
  the plan says so. `skills.external_dirs` in `config.yaml` is not captured or edited. Hermes's
  docs name no rules folder and no commands folder (reusable prompts are skills, and every
  skill is already a slash command), so rules and commands are skipped for Hermes and the plan
  says so. Its shell hooks (the `hooks:` block of `config.yaml`) are carried
  with `--include hooks` / `--apply-hooks` (see Hooks above).
- **Amp** keeps MCP servers under the flat key `amp.mcpServers` in `~/.config/amp/settings.json`
  or `settings.jsonc` (the same path under `%USERPROFILE%` on Windows; Amp's docs name no
  variable that moves it) and in a workspace's `.amp/settings.json` or `settings.jsonc`. kitbag
  edits the file in place, so comments, trailing commas, your other `amp.*` settings, your own
  servers and keys of yours on an entry (`includeTools`, ...) stay. If both spellings exist,
  `settings.json` is used and the plan says the docs don't say which wins. Amp expands `${VAR}`
  itself, so references are written as they are and no secret is written to disk. Capture reads
  one scope at a time and doesn't merge them; when a workspace and your user settings define the
  same server name, Amp uses the workspace's, and the plan says so. **Amp asks you to approve a
  workspace's MCP servers before it runs them** (`amp mcp approve <name>`, `amp mcp doctor`);
  kitbag never approves one and writes no `amp.mcpTrustedServers` or `amp.mcpPermissions`.
  A server that uses `${amp:id-token}` (an Amp orb sends its Amp ID token to the server) is neither
  captured nor written. `cwd` is dropped with a warning, a server the profile disables is not
  written (Amp documents no flag), and an SSE server is written as a plain `url` with a warning,
  since Amp has no transport key. Servers defined on ampcode.com (`amp mcp remote`), servers
  bundled in a skill's `mcp.json`, and `oauth` / `includeTools` on an entry are not captured, and
  capture says so; the display, git trailer and `amp.tools.disable` settings in the allow-list above are carried at user scope, while `amp.mcpPermissions`, `amp.dangerouslyAllowAll`, `amp.url` and the other settings are not, and Amp's hooks exist only as plugins (see Hooks, #12). Only the settings
  file at the project root is used; Amp also searches parent directories. Instructions go to
  `~/.config/amp/AGENTS.md` (Amp also reads `~/.config/AGENTS.md`, which kitbag leaves alone and
  names), and in a project to the file Amp reads: `AGENTS.md`, else `AGENT.md`, else `CLAUDE.md`
  (so no `AGENTS.md` is created that would hide them from Amp), as a managed block shared with
  the other tools using that file. Amp has no rules directory (it uses `@`-mentions in `AGENTS.md`
  and files with `globs` frontmatter), so rules are not written for it.
  **Skills** are `<name>/SKILL.md` folders with their bundled files. kitbag writes them to
  `~/.config/agents/skills/<name>/` (where `amp skill add --global` installs; under `--home`
  like the rest of `~/.config/amp`) and, in a project, `.agents/skills/<name>/`, and never to the
  `.claude/skills` folders Amp also reads, which are Claude Code's. Capture reads, in Amp's order
  (the first skill of a name wins and the plan names the one it skipped), `~/.config/agents/skills`,
  `~/.agents/skills`, `~/.config/amp/skills` and `~/.claude/skills` for the user, and
  `.agents/skills` and `.claude/skills` in the project (not parent directories), leaving out the
  Claude-compatible folders when `amp.skills.disableClaudeCodeSkills` is set and the first two
  when `amp.skills.disableGlobalAgentsSkills` is. Only skills directly under those folders are
  read; `amp.skills.path` folders, `~/.claude/plugins/cache` and skill repositories that are not
  plain folders are not. Amp reads user skills before a project's, so a user skill of the same
  name hides a project one, and the plan says so. A skill's own MCP servers (`mcp.json` next to
  `SKILL.md`, or an `mcpServers` key in its frontmatter) are not carried: Amp starts them when it
  finds the skill and its docs describe no approval for them, so capture leaves `mcp.json` out,
  apply writes neither it nor the `mcpServers` key, and both warn; put the servers in the
  profile's `mcp_servers` instead. **Commands:** Amp removed custom commands in favour of skills
  ([announcement](https://ampcode.com/news/slashing-custom-commands)), so kitbag follows its
  migration and writes a profile's commands as skills (`code-review.md` becomes
  `code-review/SKILL.md` with `name` and `description`), never into a commands folder. A command's
  argument hint, other frontmatter and `$ARGUMENTS` / `$1` substitution have no counterpart and
  are listed in the plan; a command that shares a name with a skill is skipped with a warning.
  Capture brings such a skill back as a skill, not a command.
- **Cline** keeps MCP servers under `mcpServers` in `cline_mcp_settings.json`, in
  `~/.cline/data/settings/` (the CLI, the IDE extensions and the SDK share it; `CLINE_MCP_SETTINGS_PATH`,
  `CLINE_DATA_DIR` and `CLINE_DIR` move it, in that order of precedence). The older location in
  the editor's `globalStorage/saoudrizwan.claude-dev/settings/` is not read or written. Local servers
  get `command`, `args` and `env`; remote ones `url`, `headers` and `type`: `streamableHttp`, or `sse`,
  which Cline's docs also give as the default for a URL with no `type`, so capture reads it that way.
  A server marked `disabled` is written with `disabled: true` (read back by capture), and Cline's own
  keys on an entry (`autoApprove`, `timeout` ...) are kept while the entry runs the same command or URL.
  Cline documents no env-reference syntax, so references are resolved when applied (`--secrets never`
  keeps `${VAR}` placeholders, which Cline will not expand) and the file is then 0600; `cwd` is
  dropped with a warning. Nothing else in the data directory is read: it also holds the provider
  settings, with API keys. Instructions go in a managed block in `~/.cline/rules/kitbag.md`, one of
  the global rules directories Cline reads, and to `AGENTS.md` in a project (Cline's docs list it);
  only instructions go there, so `kitbag` can't be a rule name at user scope. Rules are files of
  their own: `<name>.md` in `~/.cline/rules/` and `.cline/rules/`. A rule with globs gets a `paths`
  list in YAML frontmatter, the one conditional Cline documents; any other rule is plain markdown, and
  an on-demand rule (Cline has none) is written always-on with a first line saying when to use it.
  Capture reads the `*.md` files directly in `~/.cline/rules/`, `~/Documents/Cline/Rules/`,
  `~/Cline/Rules/`, `.cline/rules/` and `.clinerules/` (a `paths: []` rule, which never applies, is
  skipped) and lists what it leaves: nested or non-markdown files, and `.clinerules/hooks/`. It does not
  take `.cursorrules`, `.windsurfrules` or `AGENTS.md`, which Cline also detects but which belong to
  other tools. A rule that already exists in one of the other folders is updated there instead of
  copied. Commands are Cline's workflows: `<name>.md` in `~/.cline/workflows/` and `.cline/workflows/`
  (read also from `~/Documents/Cline/Workflows/` and `.clinerules/workflows/`), plain markdown with
  the prompt as the body. Cline's docs name those folders but describe no file format, so kitbag writes
  no frontmatter and a command's description and argument hint are not carried. Skills are
  `<name>/SKILL.md` directories in `~/.cline/skills/` and `.cline/skills/`, the only folders kitbag
  writes; capture also reads `.clinerules/skills/` and `.agents/skills/` (`~/.agents/skills/` at user
  scope), which belong to other tools and are never written, and the plan says when a skill of the
  same name is in one of them. The name in `SKILL.md` must match the directory name. Rules that an
  older kitbag folded into `kitbag.md` are removed from it on apply (user scope) and still read by
  capture. Agents are not carried (Cline's docs name the folders but no file format, see [Agents](rules-skills-agents.md#agents-agentsnamemd)), and Cline's hooks are not carried (see Hooks).
- **Roo Code** (the `RooVeterinaryInc.roo-cline` extension) keeps MCP servers under `mcpServers` in
  `mcp_settings.json` in the extension's global storage, and in a project's `.roo/mcp.json`, which
  wins for a server of the same name. Roo's docs don't give the global path; the file name and the
  `settings` folder come from its source, and the folder is under the editor's user data directory
  (see the table). Roo can run in other editors, so kitbag takes the first of VS Code, VS Code
  Insiders, VSCodium and Cursor whose folder for the extension exists, VS Code when none does (the
  plan warns), and capture says when more than one has it; the `roo-cline.customStoragePath` setting
  is not read, so a user who set it has to copy the file. Under `--home` the editor directories are
  looked for under that home. Local servers get `command`, `args`, `env` and `cwd`; remote ones `url`,
  `headers` and the `type` Roo requires, `streamable-http` or `sse`; a URL with no `type` is skipped
  by capture, since Roo rejects it. `disabled: true` is written for a disabled server; `alwaysAllow`,
  `timeout`, `watchPaths` and `disabledTools` on an entry are kept (`tools_deny` adds to the last). References are written as
  `${env:VAR}`, which Roo expands (its docs show it in `args`; its source expands the whole entry),
  so no secret is written. Instructions go in a managed block in `~/.roo/rules/kitbag.md` (Roo reads
  every file in that directory) and to `AGENTS.md` in a project (Roo reads it by default); only
  instructions go there, so `kitbag` can't be a rule name at user scope. Rules are files of their own:
  `<name>.md` in `~/.roo/rules/` and `.roo/rules/`, which Roo reads recursively (capture takes every
  `*.md` under them, a sub-folder's name joined to the file's). Roo's docs describe no frontmatter for
  rules, so none is written: a rule with globs, or an on-demand one, loads every time, with a first
  line saying when it applies (`_Applies when working with files matching: ..._`), which capture reads
  back into the rule's globs. Roo uses a project's `.roorules` only while `.roo/rules/` is empty, so
  kitbag never creates an empty `.roo/rules/`, and warns when its rule files would hide a `.roorules`.
  Mode-specific rules (`rules-<mode>/`, `.roorules-<mode>`) and `.roorules` are not captured or
  written (kitbag has no notion of Roo's modes), and capture lists them. Commands are
  `<name>.md` in `~/.roo/commands/` and `.roo/commands/` with `description`, `argument-hint` and
  `mode` frontmatter, the three keys Roo documents; the file name is the command name. A `mode` is
  Roo's own key (it names a Roo mode), so capture keeps it with the command and the plan says when it
  is written. Skills are `<name>/SKILL.md` directories in `~/.roo/skills/` and `.roo/skills/`, the
  only folders kitbag writes; capture also reads the cross-agent `~/.agents/skills/` and
  `.agents/skills/`, never written, and lists mode-specific `skills-<mode>/` folders without reading
  them. Roo needs a skill name of 1-64 lowercase letters, digits and single hyphens that matches the
  directory, so a skill with another name is skipped with a warning. Rules that an older kitbag folded
  into `kitbag.md` are removed from it on apply (user scope) and still read by capture. Custom
  modes (Roo's docs call them modes, not agents) and settings are not carried, and Roo's docs describe no hooks (see Hooks). A project's servers run what `.roo/mcp.json` says:
  kitbag writes no `alwaysAllow`, so Roo's own tool approval applies.
- **Continue** (VS Code and JetBrains) keeps user settings in `~/.continue/config.yaml`
  (`%USERPROFILE%\.continue\config.yaml` on Windows). kitbag edits it in place: comments, your
  models, prompts and other keys stay, and only the `mcpServers` entries it writes (and one
  `rules` entry, `kitbag-instructions`) change; a layout it can't edit in place (a flow list, a
  tab-indented one) is reported and left alone. Continue's server names are free text
  (`Browser search`); capture turns one into a kitbag name (`browser-search`), and apply finds
  the entry again under its own name, so it is not added twice. A local server takes `command`,
  `args`, `env` and `cwd`; a remote one `type: sse` or `type: streamable-http`, `url` and
  headers under `requestOptions` (the docs give a server's `requestOptions` the format of a
  model's). Keys kitbag doesn't manage (`connectionTimeout`, other `requestOptions`) are kept
  while the entry runs the same thing. Continue has no way to switch a server off in a file,
  so a server the profile disables is not written; servers from a Hub block (`uses:`) are not
  captured. Instructions: capture reads the plain-text entries of `rules` and the
  `kitbag-instructions` entry; apply writes only the paragraphs the plain-text entries don't
  already hold. The deprecated `config.json` is never read or written, and kitbag won't create
  a `config.yaml` next to one without it, because Continue would then stop loading the JSON
  (and the models in it). In a project, Continue's block files in `.continue/mcpServers/`
  (YAML, or the Claude Desktop / Cursor / Cline JSON shape) are captured; a server already in a
  YAML file there is edited in that file, new ones go to `kitbag.yaml`, and one that lives in a
  JSON file is left alone with a note. Rules are `.continue/rules/<name>.md` (`name`,
  `description`, `globs`, `alwaysApply`; `regex` isn't carried), and the instructions a managed
  block in `.continue/rules/kitbag-instructions.md`. Continue's docs describe no rules folder in
  `~/.continue`, so rules are written at project scope only. Commands are Continue's prompts, at
  user scope only: capture reads the entries of `prompts` in `config.yaml` that are written out
  there (`name`, `description`, `prompt`; a name with spaces becomes a kitbag name, as for
  servers) as commands, and apply writes each command as such an entry, the form Continue's
  reference shows, replacing an entry of the same name (keys of yours on it, such as
  `invokable`, stay) and leaving the others, including Hub prompts (`uses:`), alone. Continue's
  docs describe no prompts folder and no argument placeholder, so a project's `.continue/prompts`
  is not read or written (capture says so), `$ARGUMENTS` is written as it is (with a note), and
  the argument hint and other command frontmatter have no place and are dropped. A prompt kitbag
  wrote stays in `config.yaml` if the profile later disables the command for Continue (remove it
  by hand); undo restores the file. `kitbag status` tracks the `kitbag-instructions` entry like
  any managed instructions block: `tool edited`, `profile changed` and `both changed` are
  reported, and `sync --from continue` pulls an edit to it back into the profile. Models,
  context providers, docs, Hub blocks, YAML rule files and the other things under `.continue/`
  are not carried; Continue's docs mention no skills, so they are not carried either.
- **GitHub Copilot** and Claude Code both read a project's `.mcp.json`. kitbag writes it in
  Claude Code's shape for both (no `cwd`, no `tools`; a `cwd` is dropped with a warning), so
  applying both writes each server once, and a server the profile keeps off one of them stays
  in the file while the other still gets it. Copilot CLI reads `.mcp.json` as is. VS Code reads
  an existing workspace `.mcp.json`; the experimental `chat.mcp.workspaceRootConfig.enabled`
  setting only controls whether its Add Server flow offers that file. VS Code's
  older `.vscode/mcp.json` is deprecated and Copilot CLI doesn't read it, so kitbag only reads it
  at capture. In the user file (`~/.copilot/mcp-config.json`)
  servers get `tools: ["*"]`, or the profile's `tools_allow`; without one, an entry's own list is kept, less any denied tools
  (Copilot CLI's reference marks `tools` required). Copilot CLI documents `$VAR`, `${VAR}` and
  `${VAR:-default}` in `env` and expansion in `headers`, and VS Code `${env:VAR}` in `command`,
  `args`, `env` and `headers`; neither says references expand in `url` or `cwd`, so kitbag
  still writes them as `${VAR}` there but warns. A bare `$VAR` in a Copilot MCP file is captured
  as a reference.
  Rules become `*.instructions.md` files: an always-on rule gets `applyTo: "**"`, an on-demand
  rule no `applyTo`. A server using VS Code's `${input:...}` or `${command:...}` variables in
  `.vscode/mcp.json` is skipped at capture. Commands become VS Code prompt files
  (`.github/prompts/<name>.prompt.md`) at project scope: VS Code keeps user prompt files
  in its own profile storage, which its docs give no path for, and Copilot CLI's docs don't
  list prompt files among what it reads. At user scope a command is written as a skill,
  `$COPILOT_HOME/skills/<name>/SKILL.md`, as VS Code's migration guide converts prompt files
  (docs checked 2026-11-27; the Local harness that loads prompt files is deprecated there for
  February 2027): `name`, `description`, `argument-hint` and `disable-model-invocation: true`
  (it only runs when you type `/<name>`); `agent`, `model` and `tools` are not carried, as the
  guide says. A prompt file keeps `description`, `argument-hint` and VS Code's
  `name`, `agent`, `model` and `tools`; other command keys (`allowed-tools` ...) are left out with
  a note, and `$ARGUMENTS` is written as is with a warning, since VS Code documents
  `${input:NAME}` instead. Skills go to `$COPILOT_HOME/skills/` and `.github/skills/`, which
  Copilot CLI and VS Code both read (they also read `.claude/skills` and `.agents/skills`, which
  kitbag doesn't write for Copilot, as `.github/skills` and `~/.copilot/skills` already reach both); `name` and `description` are filled in when `SKILL.md`
  lacks them, and a name VS Code wouldn't load (not lowercase letters, digits and hyphens) is
  warned about. Custom agents go to `$COPILOT_HOME/agents/<name>.agent.md` (default
  `~/.copilot/agents/`) and `.github/agents/<name>.agent.md`, the folders Copilot CLI and
  VS Code both read; capture also reads plain `<name>.md` files there, which both accept, and
  apply writes back to such a file when it is the one already there. Chat modes are the old
  name of custom agents: capture reads `.github/chatmodes/*.chatmode.md` as agents, and apply
  writes them as `.agent.md` files in `.github/agents/`, as VS Code says to rename them, and
  leaves the old file alone (with a note). When two files have the same name, the
  `.agent.md` wins over a `.md`, and an agent over a chat mode. Agents VS Code keeps in its
  own profile storage aren't read. Copilot's own MCP and folder trust prompts are left alone.
- Apply is additive and doesn't delete entries that were removed from the profile (see above).
- **Not carried yet:** hooks only for Claude Code, and only with `--include hooks` (see
  [Hooks](hooks.md#hooks-hooks-in-kitbagtoml-and-hooks)). Capture lists what it found of these and
  leaves them out. Output styles are carried for Claude Code and, as personalities, Hermes Agent (see
  [Output styles](rules-skills-agents.md#output-styles-output-stylesnamemd)), and `outputStyle` is kept even when it
  names a style kitbag has no file for.
- **Kilo Code, Qwen Code, Junie, Augment, Factory Droid, Warp, Kiro and Trae** (added for #190):
  Kilo Code expands `{env:VAR}` only in its trusted global config, so project MCP references are
  written literally with a warning. Junie and Trae document no env-reference expansion for their
  MCP files, so secrets there are resolved at apply time (or kept with `--secrets never`). Warp
  reads a legacy `WARP.md` ahead of `AGENTS.md`, so a project that still has one shadows the
  instructions kitbag writes, and the plan warns. Kiro's CLI and IDE are separate targets
  (`kiro-cli`, `kiro-ide`) because their agent formats diverge (JSON vs markdown); everything
  else they share. Augment rules have no globs, so a file-scoped rule becomes `agent_requested`.
  Factory Droid's per-server `oauth` shape and Qwen Code's output styles are not carried, and
  no hooks are written for any of these tools yet (see `src/adapters/hook_files.rs`).
- **Encodings.** Capture reads UTF-8 (with or without a byte-order mark) and UTF-16 with a
  byte-order mark. Instructions, rules and commands in any other encoding are skipped with a
  warning. Skill supporting files are copied byte for byte. A UTF-8 byte-order mark at the
  start of a JSON or TOML config is kept when kitbag writes the file back.
- **Size limits.** Profile files are limited to 2 MiB, skills to 200 files and a whole
  profile to 64 MiB. Capture skips files that are too large with a warning, and refuses to
  write a profile over the total, so it never writes a profile that can't be applied.


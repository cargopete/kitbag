# Targets

[kitbag docs index](README.md) · [project README](../README.md)

## Targets

| Target id        | Tool              | Scopes        | MCP | Instructions | Rules      | Commands                | Skills | Agents | Output styles | Settings |
|------------------|-------------------|---------------|-----|--------------|------------|-------------------------|--------|--------|---------------|----------|
| `claude-code`    | Claude Code       | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓      | ✓             | ✓        |
| `cursor`         | Cursor            | user, project | ✓   | project      | project    | ✓                       | ✓      | ✓      | -             | user     |
| `codex`          | OpenAI Codex CLI  | user, project | ✓   | ✓            | folded     | user                    | ✓      | ✓      | -             | ✓        |
| `gemini-cli`     | Gemini CLI        | user, project | ✓   | ✓            | folded     | ✓                       | ✓      | ✓      | -             | ✓        |
| `claude-desktop` | Claude Desktop    | user          | ✓ (local servers) | -  | -          | -                       | -      | -      | -             | -        |
| `antigravity`    | Google Antigravity | user, project | ✓  | ✓            | ✓          | as skills               | ✓      | ✓      | -             | -        |
| `opencode`       | opencode          | user, project | ✓   | ✓            | folded     | ✓                       | ✓      | ✓      | -             | ✓        |
| `copilot`        | GitHub Copilot (CLI, VS Code) | user, project | ✓ | ✓    | ✓          | project; user as skills | ✓      | ✓      | -             | user     |
| `grok-build`     | Grok Build        | user, project | ✓   | ✓            | ✓*         | ✓                       | ✓      | -      | -             | -        |
| `windsurf`       | Windsurf          | user, project | user | ✓           | project    | ✓                       | project | -     | -             | -        |
| `zed`            | Zed               | user, project | ✓   | ✓            | -          | -                       | ✓      | -      | -             | user     |
| `hermes`         | Hermes Agent      | user, project | user | ✓           | -          | -                       | ✓      | -      | user          | user     |
| `amp`            | Amp               | user, project | ✓   | ✓            | -          | as skills               | ✓      | -      | -             | user     |
| `cline`          | Cline             | user, project | user | ✓           | ✓          | ✓                       | ✓      | -      | -             | -        |
| `roo`            | Roo Code (alias: `roo-code`) | user, project | ✓ | ✓    | ✓          | ✓                       | ✓      | -      | -             | -        |
| `continue`       | Continue          | user, project | ✓   | ✓            | project    | user                    | -      | -      | -             | -        |
| `vscode`         | VS Code (editor; `[editor.vscode]`) | user | -  | -            | -          | -                       | -      | -      | -             | user     |
| `kilo`           | Kilo Code         | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓      | -             | -        |
| `qwen-code`      | Qwen Code         | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓      | -             | -        |
| `junie`          | JetBrains Junie   | user, project | ✓   | ✓            | folded     | ✓                       | ✓      | ✓      | -             | -        |
| `augment`        | Augment           | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓      | -             | -        |
| `factory-droid`  | Factory Droid (alias: `factorydroid`) | user, project | ✓ | ✓           | project; user folded | ✓            | ✓      | ✓      | -             | -        |
| `warp`           | Warp              | user, project | ✓   | ✓            | folded     | as skills               | ✓      | -      | -             | -        |
| `kiro-cli`       | Kiro CLI          | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓ (JSON agents) | -       | -        |
| `kiro-ide`       | Kiro IDE          | user, project | ✓   | ✓            | ✓          | ✓                       | ✓      | ✓      | -             | -        |
| `trae`           | Trae              | user, project | project | ✓        | ✓          | ✓                       | ✓      | project | -             | -        |

`claude` is accepted as an alias for `claude-code` wherever a target id is given (`--to`,
`--from`, `targets`, `disabled_on`, and `[settings.claude]`, read as `[settings.claude-code]`;
a profile with both tables is an error); kitbag always writes and prints `claude-code`. It
never means `claude-desktop`. Likewise `grok` is an alias for `grok-build`, `factorydroid`
for `factory-droid`, and `qwencode` for `qwen-code`.

*folded*: the tool has no file-scoped rules, so rules become labelled sections of its single
instructions file. Each section records the rule's globs, and `capture` splits them back out
losslessly.

\*Grok Build has a rules directory, but no file-scoped or on-demand rules: every
rule there loads for every file. kitbag writes each rule to its own file with a first line saying
which files it is for (`_Applies when working with files matching: ..._`), and capture reads the
globs back from the frontmatter, which Grok strips before the model sees the rule.

Where things go:

| Target | User scope | Project scope |
|---|---|---|
| Claude Code | `~/.claude.json` (`mcpServers`), `~/.claude/{CLAUDE.md, rules/, commands/, skills/, agents/, settings.json}` (plugins, by reference: `enabledPlugins` and `extraKnownMarketplaces` in `settings.json`; `plugins/installed_plugins.json` is read for versions); honours `CLAUDE_CONFIG_DIR` | `.mcp.json`, `CLAUDE.md` (or `.claude/CLAUDE.md`), `.claude/{rules,commands,skills,agents}/`, `.claude/settings.json` (also `enabledPlugins` and `extraKnownMarketplaces`); capture also reads local-scope servers from `~/.claude.json` |
| Cursor | `~/.cursor/mcp.json`, `~/.cursor/commands/`, `~/.cursor/skills/`, `~/.cursor/agents/*.md` | `.cursor/mcp.json`, `.cursor/rules/*.mdc`, `AGENTS.md`, `.cursor/commands/`, `.cursor/skills/`, `.cursor/agents/*.md`; capture also reads legacy `.cursorrules` |
| Codex CLI | `$CODEX_HOME/config.toml` (default `~/.codex`; plugins, by reference: `[marketplaces.<name>]` and `[plugins."<name>@<marketplace>"]`), `$CODEX_HOME/AGENTS.md`, `$CODEX_HOME/prompts/`, `~/.agents/skills/`, `$CODEX_HOME/agents/*.toml` | `.codex/config.toml` (trusted projects only; also the same plugin tables), `AGENTS.md`, `.agents/skills/`, `.codex/agents/*.toml` |
| Gemini CLI | `~/.gemini/settings.json`, `~/.gemini/GEMINI.md`, `~/.gemini/commands/*.toml`, `~/.gemini/skills/`, `~/.gemini/agents/*.md` | `.gemini/settings.json`, `GEMINI.md`, `.gemini/commands/`, `.gemini/skills/`, `.gemini/agents/*.md` |
| Claude Desktop | `claude_desktop_config.json` in `~/Library/Application Support/Claude` (macOS), `%APPDATA%\Claude` (Windows), `~/.config/Claude` (Linux) | n/a |
| Antigravity | `~/.gemini/config/mcp_config.json`, `~/.gemini/GEMINI.md` (the same file and managed block as Gemini CLI); capture also reads `~/.gemini/AGENTS.md` and `~/.gemini/config/{AGENTS,GEMINI}.md`; `~/.gemini/config/rules/*.md`, `~/.gemini/config/skills/` (also where commands go, as skills), `~/.gemini/config/agents/<name>.md` (plugins, by reference: the `entries` of `~/.gemini/config/plugins.json`) | `.agents/mcp_config.json`, `AGENTS.md` (shared with Codex and Cursor); capture also reads `GEMINI.md` and `.agents/{AGENTS,GEMINI}.md`; `.agents/rules/*.md`, `.agents/skills/` (the same directory as Codex's project skills; commands go there too, as skills), `.agents/agents/<name>.md` (plugins, by reference: the `entries` of `.agents/plugins.json`) |
| opencode | `~/.config/opencode/opencode.json` or `opencode.jsonc` (`mcp.servers`), `~/.config/opencode/{AGENTS.md, commands/*.md, skills/<name>/, agents/*.md}` (plugins, by reference: the npm packages in the config's `plugins` array); honours `XDG_CONFIG_HOME` | `opencode.json(c)` or `.opencode/opencode.json(c)` (the first that exists, else `opencode.json`), `AGENTS.md` (shared with Codex, Cursor and Antigravity), `.opencode/{commands,skills,agents}/`; capture reads every config file there is |
| Grok Build | `$GROK_HOME/config.toml` (`[mcp_servers.<name>]`, default `~/.grok`; plugin folders, by reference: `[plugins] paths`), `$GROK_HOME/{AGENTS.md, rules/*.md, commands/*.md, skills/}` | `.grok/config.toml`, `AGENTS.md` (shared with Codex, Cursor, Antigravity and opencode), `.grok/{rules,commands,skills}/`; Grok reads project files only in folders you have trusted |
| Windsurf | `~/.codeium/windsurf/mcp_config.json` (`mcpServers`), `~/.codeium/windsurf/memories/global_rules.md`, `~/.codeium/windsurf/global_workflows/<name>.md` | `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode and Grok Build); capture also reads the legacy `.windsurfrules`; `.windsurf/rules/<name>.md`, `.windsurf/workflows/<name>.md`, `.windsurf/skills/<name>/`; Windsurf's docs describe no project MCP file, so MCP servers are not written at project scope |
| Zed | `settings.json` in `~/.config/zed` (macOS), `$XDG_CONFIG_HOME/zed` or `~/.config/zed` (Linux), `%APPDATA%\Zed` (Windows) (`context_servers`; extensions, by reference: `auto_install_extensions`), and `AGENTS.md` next to it (Zed's personal instructions), `~/.agents/skills/<name>/` (skills) | `.zed/settings.json` (`context_servers`; Zed starts these only in a trusted worktree); instructions go to the first of `.rules`, `.cursorrules`, `.windsurfrules`, `.clinerules`, `.github/copilot-instructions.md`, `AGENT.md`, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` that exists, since Zed reads only that one, and to `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Grok Build and Windsurf) when none does; `.agents/skills/<name>/` (skills; Amp writes its project skills to the same folder) |
| Hermes Agent | `$HERMES_HOME/config.yaml` (`mcp_servers`, `agent.personalities` and `display.personality`, default `~/.hermes`), `$HERMES_HOME/SOUL.md` (Hermes's identity file, the only global file it reads for instructions; capture reads only a kitbag-managed block in it), `$HERMES_HOME/skills/<name>/` (skills; capture also looks in category folders such as `skills/devops/<name>/`, and skips the skills Hermes bundled or installed from its hub) | `.hermes.md` or `HERMES.md` when the project has one (Hermes loads it before `AGENTS.md`), otherwise `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Windsurf and Grok Build); Hermes documents no project MCP file, so MCP servers are not written at project scope; `.hermes/skills/<name>/` (skills; Hermes loads them once you run `hermes skills trust`, and also reads `.agents/skills/`, which kitbag leaves to the tools that own it) |
| Amp | `~/.config/amp/settings.json` or `settings.jsonc` (`amp.mcpServers`; `%USERPROFILE%\.config\amp` on Windows), `~/.config/amp/AGENTS.md`, `~/.config/agents/skills/<name>/` | `.amp/settings.json` or `settings.jsonc` (`amp.mcpServers`; Amp asks you to approve these servers, `amp mcp approve`), `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Windsurf, Grok Build and Hermes), or `AGENT.md` / `CLAUDE.md` when that is the file Amp reads, `.agents/skills/<name>/` |
| Cline | `~/.cline/data/settings/cline_mcp_settings.json` (`mcpServers`; `CLINE_MCP_SETTINGS_PATH` names the file, `CLINE_DATA_DIR` replaces `~/.cline/data`, `CLINE_DIR` replaces `~/.cline`), `~/.cline/rules/kitbag.md` (instructions: a managed block in a file of its own; Cline reads every file in that directory), `~/.cline/rules/<name>.md`, `~/.cline/workflows/<name>.md`, `~/.cline/skills/<name>/`; capture also reads `~/Documents/Cline/Rules/`, `~/Cline/Rules/`, `~/Documents/Cline/Workflows/` and `~/.agents/skills/` | `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Grok Build, Windsurf and Zed), `.cline/rules/<name>.md`, `.cline/workflows/<name>.md`, `.cline/skills/<name>/`; capture also reads the older `.clinerules/` (rules, `workflows/`, `skills/`) and `.agents/skills/`; Cline's docs describe no project MCP file, so MCP servers are not written at project scope |
| Roo Code | `mcp_settings.json` in `<editor user data>/User/globalStorage/rooveterinaryinc.roo-cline/settings/` (`mcpServers`; the editor is VS Code, else VS Code Insiders, VSCodium or Cursor, whichever has the extension's folder: `~/.config/Code` or `$XDG_CONFIG_HOME/Code` on Linux, `~/Library/Application Support/Code` on macOS, `%APPDATA%\Code` on Windows), `~/.roo/rules/kitbag.md` (instructions: a managed block in a file of its own; Roo reads every file in that directory), `~/.roo/rules/<name>.md`, `~/.roo/commands/<name>.md`, `~/.roo/skills/<name>/`; capture also reads `~/.agents/skills/` | `.roo/mcp.json` (`mcpServers`; wins over the user file for a server of the same name), `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Grok Build, Windsurf and Zed), `.roo/rules/<name>.md`, `.roo/commands/<name>.md`, `.roo/skills/<name>/`; capture also reads `.agents/skills/` |
| Continue | `~/.continue/config.yaml` (`%USERPROFILE%\.continue\config.yaml` on Windows): `mcpServers`, for instructions a `kitbag-instructions` entry of `rules`, and for commands the `prompts` list | `.continue/mcpServers/*.yaml` (a server already defined in one of those files is edited there, new ones go to `kitbag.yaml`; JSON files there are read, not written), `.continue/rules/<name>.md`, and the instructions in `.continue/rules/kitbag-instructions.md`; `AGENTS.md` is not used, since Continue's docs don't mention it |
| Kilo Code | `~/.config/kilo/kilo.jsonc` or `kilo.json` (`mcp`, local/remote servers; honours no location variable), `~/.config/kilo/AGENTS.md`, `~/.kilo/rules/*.md`, `~/.config/kilo/commands/*.md`, `~/.kilo/skills/<name>/`, `~/.config/kilo/agents/*.md` | `kilo.jsonc` or `kilo.json` at the project root, or under `.kilo/` (`mcp`), `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Grok Build, Windsurf, Hermes, Amp, Cline, Roo Code, Zed and Factory Droid), `.kilo/rules/*.md`, `.kilo/commands/*.md`, `.kilo/skills/<name>/`, `.kilo/agents/*.md` |
| Qwen Code | `~/.qwen/settings.json` (`mcpServers`), `~/.qwen/QWEN.md`, `~/.qwen/rules/*.md`, `~/.qwen/commands/*.md`, `~/.qwen/skills/<name>/`, `~/.qwen/agents/*.md` | `.qwen/settings.json` (`mcpServers`; capture also reads a root `.mcp.json`), `QWEN.md`, `.qwen/rules/*.md`, `.qwen/commands/*.md`, `.qwen/skills/<name>/`, `.qwen/agents/*.md` |
| JetBrains Junie | `~/.junie/mcp/mcp.json` (`mcpServers`), `~/.junie/AGENTS.md`, `~/.junie/commands/*.md`, `~/.junie/skills/<name>/`, `~/.junie/agents/*.md` | `.junie/mcp/mcp.json` (`mcpServers`), `.junie/AGENTS.md` (rules folded in; capture also reads `.junie/playbook.md`, `.junie/rules/*.md` and the legacy `.junie/guidelines.md` when it is absent), `.junie/commands/*.md`, `.junie/skills/<name>/`, `.junie/agents/*.md` |
| Augment | `~/.augment/settings.json` (`mcpServers`), `~/.augment/rules/kitbag.md` (instructions, a managed block in a file of its own), `~/.augment/rules/<name>.md`, `~/.augment/commands/*.md`, `~/.augment/skills/<name>/`, `~/.augment/agents/*.md` | `.augment/settings.json` (`mcpServers`; capture also reads the gitignored `.augment/settings.local.json` overlay, which wins for a server of the same name), `.augment/rules/kitbag.md` for instructions (capture also reads the legacy `.augment-guidelines`), `.augment/rules/<name>.md`, `.augment/commands/*.md`, `.augment/skills/<name>/`, `.augment/agents/*.md` |
| Factory Droid | `~/.factory/mcp.json` (`mcpServers`), `~/.factory/AGENTS.md` (instructions and folded rules), `~/.factory/commands/*.md`, `~/.factory/skills/<name>/`, `~/.factory/droids/*.md` | `.factory/mcp.json` (`mcpServers`), `AGENTS.md` (shared with Codex, Cursor, Antigravity, opencode, Grok Build, Windsurf, Hermes, Amp, Cline, Roo Code, Zed and Kilo Code), `.factory/rules/*.md`, `.factory/commands/*.md`, `.factory/skills/<name>/`, `.factory/droids/*.md` |
| Warp | `~/.warp/.mcp.json` (`mcpServers`; a server's `cwd` is written as `working_directory`), `~/.agents/AGENTS.md` (instructions and folded rules), `~/.warp/skills/<name>/` (skills, and commands as skills) | `.warp/.mcp.json` (`mcpServers`), `AGENTS.md` (shared; a legacy `WARP.md` beside it is read by Warp ahead of it), `.warp/skills/<name>/` |
| Kiro CLI | `$KIRO_HOME/settings/mcp.json` (`mcpServers`; `KIRO_HOME` replaces `~/.kiro`), `KIRO_HOME/steering/product.md` (instructions), `KIRO_HOME/steering/<name>.md`, `KIRO_HOME/prompts/*.md`, `KIRO_HOME/skills/<name>/`, `KIRO_HOME/agents/<name>.json` | `.kiro/settings/mcp.json` (`mcpServers`), `.kiro/steering/product.md` (instructions), `.kiro/steering/<name>.md`, `.kiro/prompts/*.md`, `.kiro/skills/<name>/`, `.kiro/agents/<name>.json` |
| Kiro IDE | `~/.kiro/settings/mcp.json` (`mcpServers`), `~/.kiro/steering/product.md` (instructions), `~/.kiro/steering/<name>.md`, `~/.kiro/prompts/*.md`, `~/.kiro/skills/<name>/`, `~/.kiro/agents/*.md` | `.kiro/settings/mcp.json` (`mcpServers`), `.kiro/steering/product.md` (instructions), `.kiro/steering/<name>.md`, `.kiro/prompts/*.md`, `.kiro/skills/<name>/`, `.kiro/agents/*.md` |
| Trae | `~/.trae/user_rules/kitbag-instructions.md` (instructions), `~/.trae/user_rules/<name>.md`, `~/.trae/commands/*.md`, `~/.trae/skills/<name>/` | `.trae/mcp.json` (`mcpServers`), `.trae/rules/kitbag-instructions.md` (instructions), `.trae/rules/<name>.md`, `.trae/commands/*.md`, `.trae/skills/<name>/`, `.trae/agents/*.md` |
| GitHub Copilot | `$COPILOT_HOME/mcp-config.json` (`mcpServers`, default `~/.copilot`; plugins, by reference: `enabledPlugins` and `extraKnownMarketplaces` in `$COPILOT_HOME/settings.json`), `$COPILOT_HOME/copilot-instructions.md`, `$COPILOT_HOME/instructions/*.instructions.md`, `$COPILOT_HOME/skills/` (commands too, as skills), `$COPILOT_HOME/agents/*.agent.md` | `.mcp.json` (shared with Claude Code, written in Claude Code's shape), `.github/copilot-instructions.md`, `.github/instructions/*.instructions.md` (`applyTo`), `.github/prompts/*.prompt.md`, `.github/skills/`, `.github/agents/*.agent.md`; capture also reads `.github/mcp.json`, legacy chat modes in `.github/chatmodes/` and `.vscode/mcp.json` (`servers`), and `disabledMcpServers` from Copilot's `settings.json`; plugins, by reference: `enabledPlugins` and `extraKnownMarketplaces` in `.github/copilot/settings.json` |

How each tool receives `${VAR}` references:

| Tool | Written as | Secret on disk? |
|---|---|---|
| Claude Code | `${VAR}` / `${VAR:-default}` (expanded by Claude Code) | no |
| Cursor | `${env:VAR}` (expanded by Cursor) | no |
| Gemini CLI | `${VAR}` (expanded by Gemini CLI; defaults resolved at apply time) | no |
| Codex CLI | `env_vars = ["VAR"]`, `bearer_token_env_var`, `env_http_headers` (read from the environment by Codex) | no, for same-name env vars, bearer tokens and whole-value headers. Anything else is resolved (see below) |
| Claude Desktop | resolved value (no interpolation support) | yes, unless `--secrets never` |
| Antigravity | resolved value (its docs describe no interpolation); remote servers get `serverUrl`, SSE servers are skipped | yes, unless `--secrets never` |
| opencode | `{env:VAR}` (expanded by opencode; defaults resolved at apply time); SSE servers are skipped | no |
| GitHub Copilot | `${VAR}` / `${VAR:-default}` (expanded by Copilot); capture also reads `${env:VAR}` from `.vscode/mcp.json` | no |
| Windsurf | `${env:VAR}` (expanded by Windsurf, in `command`, `args`, `env`, `serverUrl`, `url` and `headers`); remote servers get `serverUrl`, SSE servers are skipped | no |
| Zed | resolved value (its docs describe no interpolation); SSE servers are skipped | yes, unless `--secrets never` |
| Hermes Agent | `${VAR}` (expanded by Hermes in `config.yaml`, from its environment and `~/.hermes/.env`; defaults resolved at apply time); SSE servers get `transport: sse` | no |
| Amp | `${VAR}` (expanded by Amp in `amp.mcpServers`; defaults resolved at apply time); SSE servers are written as a plain `url`, since Amp has no transport key | no |
| Cline | resolved value (its docs describe no interpolation); remote servers get `type: streamableHttp` or `sse` | yes, unless `--secrets never` |
| Roo Code | `${env:VAR}` (expanded by Roo Code; defaults resolved at apply time); remote servers get `type: streamable-http` or `sse` | no |
| Continue | `${{ secrets.VAR }}` in `args` and `env`, Continue's own syntax, which it fills from its locally stored secrets (kitbag never reads or writes them); `command`, `cwd`, `url` and headers have no documented syntax, so a reference there is resolved at apply time (file written 0600; `--secrets never` keeps the placeholder); SSE servers get `type: sse`, other remote ones `type: streamable-http` | no, in `args` and `env`; yes elsewhere, unless `--secrets never` |
| Grok Build | `${VAR}` / `${VAR:-default}` (expanded by Grok Build); an `Authorization: Bearer ${VAR}` header is written as `bearer_token_env_var = "VAR"` and read back the same way; SSE servers get `type = "sse"`, and capture reads a server named in `disabled_mcp_servers` as disabled | no |

| Kilo Code | `{env:VAR}` at user scope (expanded by Kilo in the trusted global config); at project scope `${VAR}` is written literally with a warning, because Kilo drops a project config carrying `{env:` | no at user scope; a literal reference at project scope |
| Qwen Code | `${VAR}` (expanded by Qwen Code; defaults resolved at apply time) | no |
| JetBrains Junie | resolved value (its docs describe no env-reference expansion for `mcp.json`) | yes, unless `--secrets never` |
| Augment | `${VAR}` (expanded by Augment in `settings.json`; defaults resolved at apply time) | no |
| Factory Droid | `${VAR}` (expanded by Factory Droid; defaults resolved at apply time) | no |
| Warp | `${VAR}` (expanded by Warp; defaults resolved at apply time) | no |
| Kiro CLI | `${VAR}` (expanded by Kiro; defaults resolved at apply time) | no |
| Kiro IDE | `${VAR}` (expanded by Kiro; defaults resolved at apply time) | no |
| Trae | resolved value (Trae expands only `${workspaceFolder}` in `.trae/mcp.json`) | yes, unless `--secrets never` |

A resolved value comes from your environment, or, with `apply --secrets-from`, from the
encrypted bundle for the variables it holds (see item 6 of
[Secrets: the security model](secrets.md#secrets-the-security-model)); the rows that read references
never get a value from the bundle.


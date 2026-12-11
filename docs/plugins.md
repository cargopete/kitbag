# Plugins

[kitbag docs index](README.md) · [project README](../README.md)

## Claude Code plugins, by reference: `[plugins.claude-code]`

A Claude Code plugin is someone else's code (it can bundle hooks, MCP servers, commands, agents
and skills), so kitbag never copies one. It carries only what Claude Code itself stores to find
and enable it: the marketplaces Claude Code knows (`extraKnownMarketplaces`) and the plugins it
has enabled (`enabledPlugins`), in a per-target section of `kitbag.toml`. `claude-code`,
[`copilot` and `codex`](#copilot-cli-and-codex-plugins-by-reference-pluginscopilot-pluginscodex),
[`opencode`](#opencode-plugins-by-reference-pluginsopencode),
[`antigravity`](#antigravity-plugin-folders-by-reference-pluginsantigravity) and
[`zed` and `grok-build`](#zed-extensions-and-grok-build-plugin-folders-by-reference-pluginszed-pluginsgrok-build)
have such a section; every other tool's plugin system is a documented skip (see
[Plugins not carried](#plugins-not-carried-and-what-was-re-checked)), and kitbag never
translates an id from one tool to another. A `[plugins.<other tool>]` section is
ignored with a warning.

```toml
[plugins.claude-code.marketplaces.acme-tools]     # the name Claude Code registers it under
source = { source = "github", repo = "acme/tools", ref = "v1.2.0" }   # Claude Code's own source object
autoUpdate = false                                # optional, Claude Code's own key
# disabled_on = ["claude-code"]                   # or targets = [...]; as for an MCP server

[plugins.claude-code.enabled."formatter@acme-tools"]   # <name>@<marketplace>, as in enabledPlugins
version = "1.2.0"                                 # optional: what installed_plugins.json recorded
```

A `source` is one of Claude Code's documented kinds: `github` (`repo`, optional `ref` and `path`),
`git` (`url`, optional `ref` and `path`), `url` (`url`) and `file` / `directory` (`path`; a path
in your home directory is stored as `~/...` and expanded on the machine you apply to). `ref` is
the pin: Claude Code has no setting to pin an individual plugin, so `version` is only a record,
shown in the plan and not enforced. Docs checked 2026-11-27:
[install](https://code.claude.com/docs/en/plugins/install),
[loading](https://code.claude.com/docs/en/plugins/loading),
[organization settings](https://code.claude.com/docs/en/plugins/org).

**Capture** reads `enabledPlugins` and `extraKnownMarketplaces` from `~/.claude/settings.json`
(`CLAUDE_CONFIG_DIR` honoured), or from `.claude/settings.json` with `--project`
(`settings.local.json` is not read). Plugins set to `true` are kept; `false` ones, ids that
don't come from a marketplace (`@inline`, `@skills-dir`, `@synced`, the last coming from your
claude.ai account) and marketplaces that kitbag can't carry are listed and left out: an inline
`settings` marketplace, one with a `source` kitbag doesn't know, one with request `headers` (they
can hold credentials) and a URL with credentials in it. At user scope the version of a plugin's
user-scope install is read from `plugins/installed_plugins.json` (its layout is only described in
the docs as "`scope`, `installPath` and `version`", so an entry that isn't in that form is simply
not versioned); an install there that `settings.json` doesn't enable is counted and left out. Nothing under `plugins/` (the cache, marketplace checkouts) is read into the
profile, and `enabledPlugins` / `extraKnownMarketplaces` are not in the `settings` allow-list
either. `capture --force` keeps the `targets` / `disabled_on` of the plugins it captures again.

**Apply** adds the profile's `extraKnownMarketplaces` entries and `enabledPlugins` keys to the
same settings file (user or project scope), and nothing else; it never downloads, installs or
runs a plugin, and never writes under `~/.claude/plugins`. What Claude Code does next is its
own: at user scope it fetches the declared marketplaces and the enabled plugins that aren't
cached yet the next time it starts (or run `claude plugin install <name>@<marketplace>` now).
At project scope an enabled plugin is **not** installed by the settings file: each person runs
`claude plugin install <name>@<marketplace> --scope project` once per clone, and the project's
marketplaces are registered only after the folder is trusted. The plan says which of the two
applies, and lists every marketplace (with its source) and plugin it adds. An entry already in
the file is left alone; a marketplace that differs is replaced (its `source` whole, other keys of
the entry stay), a plugin set to `false` is set to `true`, and `--no-overwrite` keeps both
and warns. A second apply is "Up to date", and `kitbag undo` restores the settings file as it
was, so plugins you installed some other way stay. Apply is additive: removing a plugin from the
profile, or disabling it with `disabled_on`, doesn't uninstall or disable it in Claude Code
(`claude plugin disable`). Plugins in `settings.local.json` are never written.

**From a git source**, plugins and marketplaces are withheld unless you pass `--trust-source`
(plugins can bundle hooks, MCP servers and commands, the same class of trust as hooks): the plan
lists each marketplace with its source and each plugin, and nothing is written for them. `kitbag
inspect` lists them under what runs commands. Not carried yet: `CLAUDE_CODE_PLUGIN_CACHE_DIR`
(the plugins directory is read at `~/.claude/plugins`), the `additionalMarketplaces` alias of
`extraKnownMarketplaces`, managed settings.

## opencode plugins, by reference: `[plugins.opencode]`

opencode loads plugins from the npm packages listed in the `plugins` array of its config
(`plugin` in opencode 1), which it installs itself at startup, and from code in its `plugins/`
folders. kitbag carries only the packages, by reference: the id is the npm spec as opencode
reads it (`opencode-x`, `opencode-x@1.2.0`, `@scope/x`; a version in the id is the pin).
opencode has no marketplaces, and `version` isn't used.

```toml
[plugins.opencode.enabled."@acme/opencode-plugin@1.2.0"]
# disabled_on = ["opencode"]                      # or targets = [...]; as for an MCP server
[plugins.opencode.enabled."opencode-notify"]
```

**Capture** reads the array from every opencode config file at the scope (`~/.config/opencode`
or the project's `opencode.json(c)` / `.opencode/opencode.json(c)`), in both its `plugins` and
`plugin` spellings, and in opencode's string, `{"package": ...}` and `[spec, options]` forms.
Left out, with a note: local paths and `file:` entries (code on that machine), anything that
isn't an npm spec (the docs don't give a git spec's syntax, so that is UNVERIFIED and not
written), `-name` entries (a plugin turned off) and the `options` of a plugin, which can hold
keys. The `plugins/` folders are plugin code and are never read into a profile.

**Apply** appends the packages that aren't listed yet to the array the config file already has
(`plugins`, or `plugin` when that is the key there or the file is in opencode 1's MCP layout; a
new array is `plugins`), in the same file the MCP servers go to, and writes nothing else. It
never installs or runs a plugin or touches `plugins/` or the cache: opencode installs the
packages itself the next time it starts, and the plan says so. A package already listed, in any
form, is left alone, including one you turned off with a `-` entry; a different pinned version
of a plain entry is replaced (not with `--no-overwrite`, and never an entry that has options). A
second apply is "Up to date", and `kitbag undo` restores the config as it was, so plugins you
added another way stay. Apply is additive. **From a git source** the packages are withheld
unless you pass `--trust-source` (a plugin runs inside opencode with its permissions); the
plan lists each one, and `inspect` lists them under what runs commands. Docs checked 2026-11-27:
[plugins](https://opencode.ai/docs/plugins/), [config](https://opencode.ai/docs/config/),
[migrating from v1](https://opencode.ai/docs/migrate-v1/). Whether opencode 2 still reads the
singular `plugin` key isn't said there, so a file kitbag creates uses `plugins`.

## Antigravity plugin folders, by reference: `[plugins.antigravity]`

An Antigravity plugin is a folder with a `plugin.json`. `agy plugin install` (from its
marketplace, a GitHub URL or a local path) unpacks one into `~/.gemini/config/plugins/<name>/`
(or a workspace's `.agents/plugins/`), and that is the install: the docs name no file that
records where it came from. What they do document, on the
[customization discovery](https://antigravity.google/docs/customization-discovery/) page, is the
`plugins.json` discovery manifest: in `~/.gemini/config/` for all your projects or in a
project's `.agents/`, with `entries` that each take a `path` (a folder to scan one level deep, or
a single plugin's folder) and optional `include_only` and `exclude` lists. That is a by-reference
mechanism, and it is the one kitbag writes: the id is the folder's path, and nothing else.

```toml
[plugins.antigravity.enabled."~/team/plugins/formatter"]   # a plugin folder (or a folder of them) on this machine
include_only = ["strict"]                         # optional: Antigravity's own entry fields
exclude = ["slow"]
# disabled_on = ["antigravity"]                   # or targets = [...]; as for an MCP server

[plugins.antigravity.enabled."tools/plugins/fmt"]  # in a project profile: a path inside the project
```

Antigravity doesn't expand `~`, so kitbag stores a path in your home directory as `~/...` and
writes it out in full on the machine you apply to. There are no marketplaces to list (the docs
give no setting for them) and no `version`.

**Capture** reads `entries` from `~/.gemini/config/plugins.json`, or `.agents/plugins.json` with
`--project`. At user scope a relative path (which Antigravity reads from `~/.gemini/config/`) is
stored in full; at project scope only a path inside the project is kept. Left out, with a note:
an entry without a `path` or with an `include_only` / `exclude` that isn't a list of names, a
path starting with `~` (Antigravity never loads it), `inherits` (other manifests on that
machine), the top-level `exclude`, and, at project scope, a path outside the project. The
plugins that `agy plugin install` put in `plugins/` are counted and left out: they are the
plugin code, and there is nothing to say where they came from, so install them again with `agy
plugin install` on the other machine. Nothing in `plugins/` is ever read into a profile.

**Apply** adds the missing folders to `entries` of the same manifest, and writes nothing else.
It never installs, fetches, copies or enables a plugin, and never touches `plugins/`: the
folder has to be on the machine already (the plan warns when it isn't), and Antigravity keeps
its own enabled / disabled state (`agy plugin enable|disable`). A folder that is already listed,
however its path is written (absolute, with a trailing slash, relative to `~/.gemini/config/`), is left alone; one
whose `include_only` / `exclude` differ from the profile's is updated (not with
`--no-overwrite`, which keeps it and warns), and the other keys of an entry stay. A relative
path is written only at project scope and only if it stays inside the project, because it means
something else in each scope and a project's manifest is committed (Antigravity's changelog says
it skips a workspace entry that points elsewhere); anything else is listed in the plan as not
written. A second apply is "Up to date", and `kitbag undo` restores the manifest as it was.
Apply is additive: removing a folder from the profile doesn't remove it from the manifest.
**From a git source** the folders are withheld unless you pass `--trust-source` (a plugin can
bundle hooks and MCP servers that run on your machine): the plan lists each one, and `inspect`
lists them under what runs commands. Not covered: where Antigravity keeps a plugin's enabled
state (its changelog says `config.json` in `~/.gemini/config/`, but no page documents the keys,
so kitbag doesn't guess them), and a plugin whose manifest says `"disabled": true` starts
disabled the first time Antigravity loads it. Docs checked 2026-11-27:
[customization discovery](https://antigravity.google/docs/customization-discovery/),
[plugins](https://antigravity.google/docs/plugins),
[build plugins](https://antigravity.google/docs/build-plugins/),
[settings](https://antigravity.google/docs/settings/),
[changelog](https://antigravity.google/docs/changelog/).

## Copilot CLI and Codex plugins, by reference: `[plugins.copilot]`, `[plugins.codex]`

Both tools list plugins and marketplaces in a settings file, so kitbag carries those lists the way
it carries Claude Code's, and never a plugin or a marketplace checkout. The ids are each tool's
own (`<name>@<marketplace>`) and are not translated. Checked against the official docs on
2026-11-27.

**Copilot CLI** reads `enabledPlugins` (`"<name>@<marketplace>": true`, "declarative plugin
auto-install") and `extraKnownMarketplaces` (`"<name>": {"source": ..., "autoUpdate": bool}`) from
`~/.copilot/settings.json` (`$COPILOT_HOME`) and a repository's `.github/copilot/settings.json`
(committed, so it applies to everyone who works in the repository and is also read by Copilot in
the cloud); a person can turn an entry off with `false` in `.github/copilot/settings.json`'s
local twin, `settings.local.json`. A marketplace `source` is `github` (`repo`, `ref`, `path`), `git`
(`url`, `ref`, `path`) or `directory` (`path`); the `url` and `file` sources of Claude Code are not
documented there, so a profile with one is refused. `autoUpdate` only counts in user settings (a
repository's is accepted and ignored). The built-in marketplace is `awesome-copilot`. The user
file is the CLI's; the repository file is also read by Copilot in the cloud and, for workspace
plugin recommendations and enablement, by VS Code (which also reads `.claude/settings.json`, where
`[plugins.claude-code]` writes at project scope). VS Code's own user-level settings are not carried
(see the end of this section). Managed (enterprise or MDM) entries can't be re-pointed or
turned off locally, and kitbag never writes the managed files.

```toml
[plugins.copilot.marketplaces.acme-tools]
source = { source = "github", repo = "acme/tools", ref = "v1.2.0" }
autoUpdate = true

[plugins.copilot.enabled."formatter@acme-tools"]
```

**Codex** reads `[marketplaces.<name>]` (`source_type` = `git` or `local`, `source` (a Git
repository location, or the absolute path of a local marketplace root), optional `ref` and, for git,
`sparse_paths`) and `[plugins."<name>@<marketplace>"]` with `enabled` from `config.toml` in
`$CODEX_HOME` (`~/.codex`), and from `.codex/config.toml` in a project that is marked as trusted.
The built-in marketplace is `openai-curated`. The profile holds Codex's own keys:

```toml
[plugins.codex.marketplaces.acme]
source = { source_type = "git", source = "https://github.com/acme/plugins.git", ref = "v1.2.0" }

[plugins.codex.marketplaces.mine]
source = { source_type = "local", source = "~/team/marketplace" }   # ~/ is expanded on apply

[plugins.codex.enabled."fmt@acme"]
```

**Capture** keeps the marketplaces and the plugins that are on (`enabled = true`). Counted and left
out, with a note: plugins set to `false`, `[plugins.*]` tables without `enabled`, the per-plugin
`mcp_servers` settings (approval modes and tool lists), `[plugins._default]` (Codex), plugins
whose marketplace isn't declared (named in the note: only the plugin is carried), a marketplace
with a source kind kitbag doesn't carry, with credentials in its URL, or (Copilot) with `headers`.
A local marketplace or `directory` path under your home directory is written as `~/...`.
Nothing under `~/.copilot/installed-plugins/` or `~/.codex/plugins/` is read.

**Apply** adds the profile's marketplaces and plugins to the settings file, in the same file as the
MCP servers, and nothing else: a marketplace already there with the same source is left alone, a
different one is replaced (Codex: key by key, so the keys Codex keeps itself stay), a plugin
switched off is switched on, and `--no-overwrite` keeps all of those and says so. The plan lists
every marketplace (with its source) and plugin it adds, and says that kitbag doesn't install
anything: Copilot CLI installs the `enabledPlugins` entries itself, and Codex fetches a configured
marketplace and installs or refreshes its configured plugins itself (`codex plugin marketplace
upgrade` does it now; exactly when Codex does it on its own is UNVERIFIED, the docs say "during
marketplace refresh"). A second apply is "Up to date", and `kitbag undo` restores the file; apply
is additive, so removing a plugin from the profile doesn't remove it from the file. **From a git
source** the plugins and marketplaces are withheld unless you pass `--trust-source` (a plugin can
bundle hooks, MCP servers and skills): the plan lists each one and `inspect` lists them under what
runs commands.

Docs: Copilot CLI,
[configuration directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference)
(user and repository settings, `enabledPlugins`, `extraKnownMarketplaces`),
[enterprise managed settings](https://docs.github.com/en/copilot/reference/enterprise-managed-settings-reference)
(the marketplace `source` kinds),
[plugins](https://docs.github.com/en/copilot/concepts/customizations/plugins); Codex,
[config reference](https://learn.chatgpt.com/docs/config-file/config-reference) (`marketplaces.<name>.*`,
`plugins.<plugin>.enabled`),
[packaging plugins](https://developers.openai.com/plugins/build/plugins) (enabling a plugin for a
repo, `codex plugin marketplace add`).

## Zed extensions and Grok Build plugin folders, by reference: `[plugins.zed]`, `[plugins.grok-build]`

**Zed** installs the extensions listed in `auto_install_extensions` of its user `settings.json`
(`{"html": true, "docker-compose": false}`: `true` installs, `false` means never) from its gallery,
by itself. The profile lists the extension ids; no extension files are copied, and Zed's
`installed/` and `work/` folders are never read.

```toml
[plugins.zed.enabled."html"]
[plugins.zed.enabled."toml"]
```

Capture carries the ids set to `true` and counts the ones set to `false`. Apply adds missing ids as
`true` (an id set to `false` is switched to `true`, not with `--no-overwrite`), keeps the comments of
the JSONC file, and is additive. It writes at user scope only: Zed's docs describe the setting
only for the user's `settings.json`, not a project's `.zed/settings.json` (UNVERIFIED), so project
scope says so and writes nothing. An extension can bundle language servers and MCP servers, so
from a git source it is withheld unless you pass `--trust-source`.
Docs (2026-11-27): [installing extensions](https://zed.dev/docs/extensions/installing-extensions),
[all settings](https://zed.dev/docs/reference/all-settings) (`auto_install_extensions`).

**Grok Build** loads plugins from `./.grok/plugins/`, `~/.grok/plugins/`, marketplace installs, the
`--plugin-dir` flag, and "extra paths under `[plugins] paths` in `~/.grok/config.toml`". That list
of folders is the by-reference layout, and kitbag carries it like Antigravity's, with the folder's
path as the id (`~/...` for the home directory, which kitbag expands when it applies, because the docs
don't say Grok Build expands `~`):

```toml
[plugins.grok-build.enabled."~/team/plugins/formatter"]
```

Capture reads `paths` in the user `config.toml`; a relative path is not carried (the docs don't say
what it is relative to, UNVERIFIED), and the names in `[plugins] enabled` / `disabled` are counted
and left out, since they name plugins that have to be installed first. Apply appends the missing
folders to `[plugins] paths` of the user config (a folder that is already listed, however it is
written, is left alone), warns when the folder doesn't exist on this machine, and never copies or
installs a plugin. Project scope writes nothing: `.grok/config.toml` may hold `[plugins]`, but
the docs don't say what a relative path in it means, and an absolute one is specific to one
machine. Marketplace sources (`[[marketplace.sources]]` in `config.toml` and
`~/.grok/plugins/known_marketplaces.json`) are named in the docs without a layout for their
entries (UNVERIFIED), so they are not written, and a profile with `[plugins.grok-build.marketplaces]`
is refused. Grok Build also reads Claude Code's marketplaces and plugins by itself, which
`[plugins.claude-code]` already carries. Plugins from a git source need `--trust-source`.
Docs (2026-11-27): [skills, plugins and marketplaces](https://docs.x.ai/build/features/skills-plugins-marketplaces),
[settings reference](https://docs.x.ai/build/settings/reference).

## Plugins not carried, and what was re-checked

Checked against each tool's official docs on 2026-11-27; none of these documents a way to list
a plugin by reference that kitbag could write without copying plugin code or running an install.

- **Antigravity's installed plugins** (the folders in `~/.gemini/config/plugins/` made by `agy
  plugin install`, from its marketplaces `antigravity-plugins-official` and
  `antigravity-plugins-partners`, a GitHub URL or a local path): the folder is the install and
  holds the plugin code, `agy plugin list --json` reports their `source` and `enabled`
  state but no file that holds it is documented (the changelog says `config.json`, with no keys),
  and no setting lists marketplaces. Only the local folders in `plugins.json` are carried, above.
  ([plugins](https://antigravity.google/docs/plugins), [build plugins](https://antigravity.google/docs/build-plugins/))
- **Gemini CLI**: "Gemini CLI loads extensions from `<home>/.gemini/extensions`", and `gemini
  extensions install` "creates a copy of the extension" there; each extension holds a
  `gemini-extension.json`. The docs name no file that records an install source or whether it is
  enabled (extensions are on by default; `--scope user|workspace` turns one off, and the docs
  don't say where that is kept), and no `settings.json` key lists them, so `extension-enablement.json`
  stays UNVERIFIED and kitbag doesn't guess it. The one by-reference route is the `gemini
  extensions link <path>` command, which creates a symbolic link to a development directory;
  that is a command rather than a documented layout, and a link's target is a directory on that
  machine, so it isn't carried. The docs also say Gemini CLI was replaced by Antigravity CLI for
  unpaid-tier and Google One users on June 18th, 2026.
  ([extensions](https://geminicli.com/docs/extensions/), [reference](https://geminicli.com/docs/extensions/reference/))
- **Claude Desktop**: the only filesystem layout its docs give for plugins that you could set up
  is the organization plugins directory (`/Library/Application Support/Claude/org-plugins/` on
  macOS, `C:\Program Files\Claude\org-plugins\` on Windows, none on Linux). An administrator owns
  it (root or administrators only, on purpose) and it holds the plugins themselves, so kitbag
  doesn't write there. A user's own plugins are added in the app and, in the docs of Claude Desktop on third-party platforms, kept under
  `local-agent-mode-sessions/.../cowork_plugins/` in its data directory (`~/Library/Application
  Support/Claude-3p/`, `%LOCALAPPDATA%\Claude-3p\`, `~/.config/Claude-3p/`), which holds the
  plugin code and whose full path the docs elide; they list no file to record one by reference.
  Marketplaces are set by an administrator (`allowedPluginMarketplaces` and the other policy
  keys) or in the app. A Code session reads Claude Code's own `~/.claude/` setup, which is
  carried under `[plugins.claude-code]`.
  ([extensions](https://claude.com/docs/third-party/claude-desktop/extensions),
  [data storage](https://claude.com/docs/third-party/claude-desktop/data-storage))
- **Amp**: plugins are `.ts` / `.js` files or `<name>/index.ts` folders in `.amp/plugins/`,
  `~/.config/amp/plugins/` (`$XDG_CONFIG_HOME/amp/plugins/`, `%USERPROFILE%\.config\amp\plugins\`
  on Windows) or the hosted personal and workspace repositories; `amp plugins add <url>` and
  the share-URL import end with files in one of those places. The docs describe no
  `settings.json` key or manifest that lists plugins by reference, and no marketplace, so
  there is only plugin code to copy. ([plugins](https://ampcode.com/docs/markdown/customize/plugins))
- **Cline**: plugins are SDK code, passed to a session as `extensions` or as `pluginPaths`
  (absolute paths to `.ts` files), or installed with `cline plugin install` (file URLs, npm, git
  or local paths), and the docs don't say where that records an install or that a settings
  file lists them. ([SDK plugins](https://docs.cline.bot/sdk/plugins.md))

- **Cursor**: plugins are installed in the **Customize** page of the app (project or user scope,
  stored where the docs don't say), team marketplaces are set in the dashboard (Plugins & MCPs)
  by an admin, and the one folder named, `~/.cursor/plugins/local`, holds the plugin code itself
  (a symlink there loads only if it points to a directory inside that folder). The docs name no
  settings key or file that lists a plugin or marketplace by reference.
  ([plugins](https://cursor.com/docs/plugins), [reference](https://cursor.com/docs/reference/plugins))
- **Hermes Agent**: `hermes plugins install owner/repo` clones into `~/.hermes/plugins/<name>/`
  and records the source and revision in a `.install-metadata.json` inside the install, so the
  folder is the install. `plugins.enabled` in `config.yaml` is a list of plugin *names* that are
  only enabled once installed ("plugins install disabled by default, enabling is an explicit
  step"), and a `hermes-pack.yaml` is read only by `hermes plugins pack install`, a command that
  clones the repositories and asks for consent plugin by plugin. A name list without the install,
  or a file only a network install reads, is not a by-reference layout, so none is written.
  ([plugins](https://hermes-agent.nousresearch.com/docs/user-guide/features/plugins))
- **Windsurf**: the plugins its docs describe are the Windsurf plugin for JetBrains IDEs (an
  editor integration, in maintenance mode) and Cascade's MCP "plugins", which are the servers in
  `mcp_config.json` that kitbag already carries as MCP servers. Its editor extensions come from
  the Open VSX marketplace (a Marketplace URL setting in the app), and no page lists them by
  reference for an AI tool.
  ([plugins](https://docs.devin.ai/windsurf/plugins/getting-started), [MCP](https://docs.windsurf.com/plugins/cascade/mcp))
- **Roo Code**: no plugin system. Its Marketplace installs MCP servers (`mcp_settings.json`,
  `.roo/mcp.json`) and modes (`custom_modes.yaml`, `.roomodes`) into files, with no key that lists
  marketplace items by reference.
  ([marketplace](https://roocodeinc.github.io/Roo-Code/features/marketplace))
- **Continue**: no plugin system; the hub's blocks (models, rules, MCP servers, prompts) are
  configuration items that `config.yaml` references with `uses`, not code a tool installs. ([blocks](https://docs.continue.dev/customize/overview))

Every other target with a plugin or extension system is carried above or is one of these skips,
except the one gap below. What each carried tool still
leaves to the tool itself: Claude Code, Copilot CLI and Codex fetch the plugins; opencode installs
its packages; Zed downloads its extensions; Antigravity and Grok Build load the folders and keep
their enabled state.

**Documented, not carried (dated skip, 2026-11-27; #12 closes):** VS Code's user-level plugin settings for the
Copilot agent. Re-read 2026-11-27 ([agent plugins](https://code.visualstudio.com/docs/agent-customization/agent-plugins),
[plugin reference](https://code.visualstudio.com/docs/agents/reference/agent-plugin-reference),
[AI settings](https://code.visualstudio.com/docs/agents/reference/ai-settings),
[settings files](https://code.visualstudio.com/docs/configure/settings)). Two Experimental settings
go in `settings.json`: `chat.plugins.marketplaces` (default
`["github/copilot-plugins", "github/awesome-copilot"]`; an array of `owner/repo` with an optional
`#<ref>` (a branch, tag or 40-character commit SHA), an HTTPS or SCP-style git remote, or a
`file:///` URI of a marketplace already cloned) and `chat.pluginLocations` (default `{}`; a map of
plugin directory to `true` / `false`, "to register an existing development directory without
installing it"). Both are by reference and their shapes are documented, and the settings page names
the default profile's user file for Code (`%APPDATA%\Code\User\settings.json`, `~/Library/Application
Support/Code/User/settings.json`, `~/.config/Code/User/settings.json`). They are still not written,
because the docs leave four things open that kitbag would otherwise have to guess:

- **Which file.** Other profiles keep their settings in `.../User/profiles/<profile ID>/settings.json`,
  and no page says how to tell which profile is active; Code Insiders and VSCodium are not named at
  all. Remote windows use the separate "Remote settings" file, which has no documented path.
- **Replace or add.** `chat.plugins.marketplaces` is described as "additional" marketplaces, but its
  default value already holds the two built-in ones. No page says whether a user's array replaces
  that default or is added to it, so a write that is meant to be additive could drop the built-in
  marketplaces (UNVERIFIED either way).
- **Enablement.** `chat.plugins.enabled` is `false` by default, can be managed by an organization,
  and the docs say nothing on whether a tool other than VS Code itself should switch it on. A
  marketplace "does not install or enable" its plugins, and `chat.plugins.enabledPlugins` is only
  described for enterprise policy.
- **A tool name.** The `copilot` target is Copilot CLI and the repository's
  `.github/copilot/settings.json`; VS Code's own file would need a separate target (the docs give
  no reason to mix the two) and a profile shape for marketplaces without a name.

Nothing in the `.github/copilot/settings.json` carry above depends on this: VS Code reads
`enabledPlugins` and `extraKnownMarketplaces` from that file, which `[plugins.copilot]` and
`[plugins.claude-code]` already write. Also not writable from the docs, and therefore not a gap
in kitbag: Grok Build's marketplace sources and project-level `[plugins] paths` (no entry shape
or path meaning is documented), and Zed's project-level `auto_install_extensions` (UNVERIFIED).

## Plugins: `rules/` at the root, no `kitbag.toml`

`apply`, `diff`, `status`, `sync` and `doctor` also take a plugin directory, or a git URL to
one (`github:owner/plugin`, `https://…/repo.git//plugins/name`), following the idea of a
portable `rules/` directory in agent plugins. A plugin is a directory with a `rules/`
directory of `*.md` files at its root, one rule per file named after the file, and no
`kitbag.toml` (a directory with a `kitbag.toml` is always loaded as a profile):

```text
my-plugin/
├── .claude-plugin/plugin.json   # optional; its "name" names the plugin
├── rules/
│   ├── typescript.md
│   └── testing.md
├── commands/                    # optional, as in a profile
└── skills/                      # optional, as in a profile
```

A rule's frontmatter is the profile's: `globs` (a list or a comma-separated string),
`alwaysApply` and `description`; `paths` and `applyTo` are accepted as names for `globs`. A
rule without frontmatter, or without any of these fields, applies everywhere. Tools that
can't scope a rule to files (Codex, Gemini CLI) still load it, always on, in the folded rules
section labelled with its globs, as for a profile (see the table above).

kitbag reads the plugin in memory and writes nothing into it. The plugin's name, used for its
managed block and in kitbag's records, is the `name` in `.claude-plugin/plugin.json` or a
root `plugin.json`, if one is there; otherwise it is the directory's name (for a git URL, the
sub-directory's or the repository's) as a slug, like `My Plugin` -> `my-plugin`. A plugin has
no instructions, MCP servers or settings (an `instructions.md` in it is not read, with a
warning); `commands/` and `skills/` are read as in a profile, and `agents/` is not read,
since a plugin's agents are Claude Code subagents (this is kitbag's own plugin directory; Claude
Code's plugins are carried by reference, see the section above).
A plugin from a git URL is a git source, with the same rules as a git profile. `sync --from`
doesn't work on a plugin, since that writes the edits into a profile. `kitbag undo` takes the
plugin's rules out again (its own rule files and managed block, nothing you wrote), even
after the plugin directory is gone.


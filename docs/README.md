# kitbag documentation

The [README](../README.md) has the short version: what kitbag is, how to install it and a quick start. These pages hold the detail, one topic per file.

- [Targets](targets.md): Which tools kitbag reads and writes, and what each one supports.
- [The profile format](profile-format.md): `kitbag.toml`, MCP servers (including per-tool lists, tool allow/deny lists and OAuth).
- [Rules, commands, skills, agents and output styles](rules-skills-agents.md): The markdown-based parts of a profile.
- [Hooks](hooks.md): `[[hooks]]` in `kitbag.toml`, and the opt-in `hooks/` folder.
- [Memory notes](memory.md): The opt-in `memory/` folder.
- [Plugins](plugins.md): Plugins carried by reference, plugins not carried, and a profile that is itself a plugin.
- [Editor extensions and settings](editor.md): `[editor.vscode]` and `[editor.zed]`.
- [Secrets: the security model](secrets.md): How secrets are redacted, referenced, bundled and encrypted.
- [Safe apply](safe-apply.md): What `apply` does and does not write, trust flags and scanning a profile.
- [Keeping instructions in sync](instruction-sync.md): `sync` and managed instruction blocks.
- [Second machine and dotfiles](second-machine.md): Using one profile on several machines.
- [Applying on a remote host over SSH](remote.md): `--remote`, devcontainers and Remote-SSH.
- [Which instruction files does a tool load?](instruction-files.md): `doctor --why`.
- [Profile size and MCP token cost](budget.md): `doctor --budget` and `--mcp-tokens`.
- [Sessions](sessions.md): Saved conversations.
- [Commands](commands.md): Every command, its flags, and what a source can be.
- [Adding an adapter](adding-an-adapter.md): A walkthrough for a new target.
- [Format notes and known limitations](format-notes.md): Per-tool format details and what is not carried.

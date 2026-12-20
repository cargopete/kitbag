# kitbag

**Pack your AI agent setup once, unpack it into any coding tool.**

[![CI](https://github.com/cargopete/kitbag/actions/workflows/ci.yml/badge.svg)](https://github.com/cargopete/kitbag/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

![kitbag capturing a Claude Code setup, applying it to Cursor, and undoing](docs/demo.gif)

Compared with ruler, rulesync and caliber, kitbag is for your personal setup: capture MCP servers, rules and skills from the tools you already use, keep secrets as env refs, and apply the same profile on every tool and every machine, with a plan and undo.

| | kitbag | ruler | rulesync | caliber |
|---|---|---|---|---|
| Starts from | The setup already on your tools (`capture`) | A `.ruler/` folder in the project | Unified `.rulesync/` files | An agent-written setup, then continuous sync |
| Ships as | One static binary (macOS, Linux, Windows) | Node.js | npm | npm / `npx` |

kitbag captures your MCP servers, instructions, rules, slash commands, skills and settings
from the AI coding tools you already use. It stores them as a small, git-friendly **profile** with secrets
redacted and applies that profile to any other tool in one step. Claude Code, Cursor,
OpenAI Codex CLI, Gemini CLI, Claude Desktop, Google Antigravity, opencode (the last two
for MCP servers and instructions), GitHub Copilot (MCP servers, instructions, rules, prompt files and skills; user-level commands as skills)
xAI's Grok Build CLI, Windsurf, Zed, Hermes Agent, Amp, Cline, Roo Code and Continue (the last seven for MCP servers and instructions; Hermes also for skills and shell hooks, Zed and Amp also for skills, Windsurf also for commands (workflows) and, in a project, rules and skills, Continue also for project rules and, at user scope, commands, Cline and Roo Code also for rules, commands and skills), Kilo Code, Qwen Code, JetBrains Junie, Augment, Factory Droid, Warp, Kiro CLI, Kiro IDE and Trae are supported, at user and
project scope (Trae's MCP servers and subagents are project-only; see the [targets table](docs/targets.md)).

> [!IMPORTANT]
> **Status: early release (v0.1).** kitbag works today and is tested against real setups,
> and it's improving quickly. Two things to know while it matures:
>
> - **Secret redaction is best-effort.** It catches the common key formats, secret-named
>   fields, auth headers and URL passwords, but it is known to miss some formats (see the
>   [open security issues](https://github.com/cargopete/kitbag/issues?q=is%3Aissue+is%3Aopen+label%3Asecurity)).
>   Review a captured profile before you share or commit it.
> - **Only apply profiles from git sources you trust.** A remote profile can define MCP
>   servers that run commands on your machine. kitbag doesn't add or change them unless you
>   name them with `--allow-git-mcp`, and drops the profile's permission rules, hooks and
>   shell snippets unless you pass `--trust-source`. Hooks, which run commands by
>   themselves, are never written without `--apply-hooks` either, from any source.
>   `kitbag diff` shows what would change before you apply.
>
> Details and how to report a problem: [SECURITY.md](SECURITY.md).

```console
$ kitbag capture --from claude-code -o ~/dotagents     # read your setup, redact secrets
$ kitbag apply ~/dotagents --to cursor,codex           # show the plan, ask, write, back up
$ kitbag undo                                          # changed your mind
```

## Why

Every new agent harness starts empty. You re-add the same MCP servers, copy `CLAUDE.md` into
`AGENTS.md`, rewrite rules in yet another frontmatter dialect, and paste API keys into one more
JSON file. kitbag makes that setup portable: the setup lives in one versioned profile (in your
dotfiles or a team repo), and each tool gets it in its own native format.

- **One format, many tools.** Each adapter knows where its tool keeps its config and how it
  spells things, e.g. `${env:VAR}` vs `${VAR}`, `.mdc` vs `paths:` frontmatter, TOML vs JSON.
- **Secrets are kept out of the profile (best-effort).** Values are redacted to `${ENV_VAR}`
  references on capture; review the profile before sharing it. On apply, they are written in each tool's own interpolation syntax wherever it has one.
- **Safe by default.** `apply` lists what it will change and asks first; `kitbag diff` (or
  `apply --dry-run`) shows the full diff. It merges into existing configs without touching
  anything else (comments and formatting included), backs up every file,
  and `kitbag undo` reverts.
- **A single static binary** for macOS, Linux and Windows. No runtime needed.

## 30-second quickstart

```sh
# Install (pick one)
brew install cargopete/tap/kitbag
cargo install kitbag
cargo binstall kitbag    # prebuilt binary, no compiling
npx kitbag
curl -fsSL https://raw.githubusercontent.com/cargopete/kitbag/main/install.sh | sh

# See which tools kitbag found and what each supports
kitbag list-targets

# Capture what you have now (tools detected automatically, or pass --from)
kitbag capture -o ~/dotagents
git -C ~/dotagents init && git -C ~/dotagents add -A && git -C ~/dotagents commit -m "My agent setup"

# Preview, then apply to another tool
kitbag diff  ~/dotagents --to codex
kitbag apply ~/dotagents --to codex

# On a new machine: apply straight from git
kitbag apply github:you/dotagents --to all

# Someone else's bag: see what's in it, and what it would run and write, first
kitbag inspect github:someone/agents@v1.0 --to all

# A public starter profile, with no setup and nothing written
kitbag diff github:cargopete/dotagents --to all
```

Starting from scratch? `kitbag init my-profile` writes a commented starter profile, and
[`examples/profile`](examples/profile) shows a realistic one. `kitbag new rule|skill|command NAME
[PROFILE] [--dry-run]` adds a minimal template and never overwrites. The same profile is published
at [`github:cargopete/dotagents`](https://github.com/cargopete/dotagents), which you can
preview with `kitbag diff github:cargopete/dotagents --to all`.

## Documentation

The full reference lives in [docs/](docs/README.md), one topic per file:

- [Targets](docs/targets.md): Which tools kitbag reads and writes, and what each one supports.
- [The profile format](docs/profile-format.md): `kitbag.toml`, MCP servers (including per-tool lists, tool allow/deny lists and OAuth).
- [Rules, commands, skills, agents and output styles](docs/rules-skills-agents.md): The markdown-based parts of a profile.
- [Hooks](docs/hooks.md): `[[hooks]]` in `kitbag.toml`, and the opt-in `hooks/` folder.
- [Memory notes](docs/memory.md): The opt-in `memory/` folder.
- [Plugins](docs/plugins.md): Plugins carried by reference, plugins not carried, and a profile that is itself a plugin.
- [Editor extensions and settings](docs/editor.md): `[editor.vscode]` and `[editor.zed]`.
- [Secrets: the security model](docs/secrets.md): How secrets are redacted, referenced, bundled and encrypted.
- [Safe apply](docs/safe-apply.md): What `apply` does and does not write, trust flags and scanning a profile.
- [Keeping instructions in sync](docs/instruction-sync.md): `sync` and managed instruction blocks.
- [Second machine and dotfiles](docs/second-machine.md): Using one profile on several machines.
- [Applying on a remote host over SSH](docs/remote.md): `--remote`, devcontainers and Remote-SSH.
- [Which instruction files does a tool load?](docs/instruction-files.md): `doctor --why`.
- [Profile size and MCP token cost](docs/budget.md): `doctor --budget` and `--mcp-tokens`.
- [Sessions](docs/sessions.md): Saved conversations.
- [Commands](docs/commands.md): Every command, its flags, and what a source can be.
- [Adding an adapter](docs/adding-an-adapter.md): A walkthrough for a new target.
- [Format notes and known limitations](docs/format-notes.md): Per-tool format details and what is not carried.

## Install

- **Homebrew:** `brew install cargopete/tap/kitbag` using the [official tap](https://github.com/cargopete/homebrew-tap).
- **Cargo:** `cargo install kitbag` (from [crates.io](https://crates.io/crates/kitbag)). For unreleased changes,
  `cargo install --git https://github.com/cargopete/kitbag kitbag`, or `cargo install --path .` from a checkout.
- **Prebuilt binaries:** static builds for Linux (x86_64/aarch64, musl), macOS (Intel and
  Apple Silicon) and Windows (x86_64/arm64) are attached to each
  [GitHub Release](https://github.com/cargopete/kitbag/releases), with SHA-256 checksums and
  a signed build provenance attestation; check an archive with
  `gh attestation verify kitbag-<target>.tar.gz -R cargopete/kitbag`.
- **Script:** `curl -fsSL https://raw.githubusercontent.com/cargopete/kitbag/main/install.sh | sh`.
  It verifies the checksum (and stops if it can't), replaces an existing binary in one rename,
  and installs to `~/.local/bin`. Set `KITBAG_VERSION` or
  `KITBAG_INSTALL_DIR` to change either. On Windows, use
  `irm https://raw.githubusercontent.com/cargopete/kitbag/main/install.ps1 | iex`.
  The same scripts are attached to each [GitHub Release](https://github.com/cargopete/kitbag/releases),
  so you can pin the installer to a tag:
  `curl -fsSL https://github.com/cargopete/kitbag/releases/download/vX.Y.Z/install.sh | sh`.

Building needs Rust 1.88 or newer.

Shell completions: `kitbag completions bash|zsh|fish|powershell|elvish` prints the script,
with target ids after `--to` and `--from` (the first id of a comma list).

```sh
eval "$(kitbag completions bash)"                                # in ~/.bashrc
kitbag completions zsh > ~/.zfunc/_kitbag                        # with fpath+=~/.zfunc before compinit
kitbag completions fish > ~/.config/fish/completions/kitbag.fish
kitbag completions powershell | Out-String | Invoke-Expression   # in $PROFILE
eval (kitbag completions elvish | slurp)                         # in rc.elv
```

## Development

```sh
cargo test                                  # unit + integration tests (fixtures, temp dirs only)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The tests never touch your real config. They copy `tests/fixtures` into temporary directories
and run the CLI with `KITBAG_HOME` and `KITBAG_STATE_DIR` pointing there.

## License

[MIT](LICENSE) © Petko Pavlovski

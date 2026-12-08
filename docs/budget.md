# Profile size and MCP token cost

[kitbag docs index](README.md) · [project README](../README.md)

## How much text does my profile load up front?

Instructions, and the name and description of every rule and skill, are in the model's context
before your first prompt. `kitbag doctor SOURCE --budget` counts them per tool:

```console
$ kitbag doctor examples/profile --budget --to claude-code
Always-loaded text from 'example'
  Claude Code  531 bytes, ~134 tokens
    instructions instructions                     296 bytes  ~74 tokens
    rule         rust                              20 bytes  ~5 tokens
    rule         security-review                   85 bytes  ~22 tokens
    skill        release-notes                    130 bytes  ~33 tokens
```

Bytes are UTF-8; tokens are about 4 characters each, rounded up, as for `--mcp-tokens`, and a
tool's total is the sum of its items. Rule and skill bodies are not counted. A tool that has no
home for rules or skills is not counted for them. A rule or skill with no description is listed
as a warning, not a problem. `--json` prints one object with `tools` (`id`, `name`, `bytes`,
`tokens`, `items`) and `findings`. The exit status is 0, or 1 when `--max-tokens N` is given and
a tool's total is over N. It can't be combined with `--why` or `--mcp-tokens`.

## How many tokens do my MCP servers cost?

Every MCP server's tool definitions are sent to the model before your first prompt.
`kitbag doctor --mcp-tokens` estimates that cost per tool, so you can see which servers to
switch off (with `targets` / `disabled_on`, see above). For example (the numbers are made up):

```console
$ kitbag doctor ~/dotfiles/kitbag --to claude,cursor --mcp-tokens
...
MCP tool definitions
  Claude Code
    github      ~5,830 tokens  26 tool(s)
    linear      skipped remote (http) server, not contacted: its URL and headers may carry credentials
    playwright  ~3,410 tokens  21 tool(s)
    total       ~9,240 tokens from 2 server(s)
  Cursor
    github      ~5,830 tokens  26 tool(s)
    linear      skipped remote (http) server, not contacted: its URL and headers may carry credentials
    playwright  skipped disabled for this tool in the profile (not in its 'targets'); not counted
    total       ~5,830 tokens from 1 server(s)
```

This **runs the servers' commands**, so it is off unless you pass the flag; plain `doctor`
starts nothing. That includes the servers in a project's own config (`.mcp.json` and the like)
under `--project`, so only use it on setups you trust. From a git `SOURCE`, a server is only
started if you allow it, as for `apply`: name it with `--allow-git-mcp NAMES`, or pass
`--allow-git-mcp` with no names or `--trust-source` to allow them all; the others are listed as
skipped with the flag to pass.

Each local server is started once, with its `${VAR}` references filled in from your
environment, asked for its tools, and stopped; it gets `--mcp-timeout SECS` (default 10) in
all. On Linux and macOS it runs in a process group of its own and the whole group is stopped,
so a wrapper such as `npx`, `uvx` or `sh -c` can't leave the real server running. On Windows
only the process kitbag started is stopped, and a bare command such as `npx` also finds
`npx.cmd` (through `PATHEXT`). A relative `cwd` (or a relative `command` such as
`./server.js`) is taken from where you run doctor, not from the profile or project. A server that fails to start, exits or times out is reported and the others
are still counted; this is not a doctor problem, so doctor still exits 0. A server needing a
variable that isn't set is not started. kitbag doesn't show or keep
anything a server prints: its error output is discarded and its tool list is only counted.
Remote servers are not contacted, since their URL and headers may carry credentials.

With a profile (`SOURCE`), its servers are counted for each tool they apply to, and a server
disabled for a tool is shown as skipped and not counted against it. Without one, the servers
in each tool's own config are counted, and ones disabled there are skipped.

The count is an estimate: the characters of each tool's name, description and input schema
as compact JSON, divided by 4. It is not any model's exact tokenizer, and tools may add some
wrapping of their own.


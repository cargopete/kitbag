# Applying on a remote host over SSH

[kitbag docs index](README.md) · [project README](../README.md)

## Applying on a remote host over SSH

For an SSH remote-development box, a devcontainer you can `ssh` into, or a cloud VM, whose
home has none of your setup, add `--remote` to `apply` or `diff`:

```sh
kitbag diff  ~/dotagents --remote you@devbox --to claude-code --exit-code
kitbag apply ~/dotagents --remote you@devbox --to claude-code
```

kitbag runs your own `ssh` (your `~/.ssh/config`, agent, jump hosts and known-hosts checks apply
as when you type `ssh you@devbox`; kitbag adds no options, stores no credentials and asks for
no password). It copies the profile to a private temporary directory on the host, runs the
kitbag there to show you the plan and diff in your terminal, asks you to confirm (`--yes` skips
that; `--dry-run` stops after the plan), applies, and removes the copy. `diff --remote` shows
what `apply` would change there and writes nothing; with `--exit-code` it exits 1 when there is
a difference. The apply is recorded in the **host's** state directory, so you revert it on the
host: `kitbag undo --remote you@devbox` (add an ID to undo a specific apply, or `--force`, as with a
local undo), or `ssh you@devbox kitbag undo` there. `undo --remote` runs the host's kitbag against
the host's own state directory (`~/.local/state/kitbag`, or its `XDG_STATE_HOME`;
`%LOCALAPPDATA%\kitbag` on a Windows host); it uploads
nothing and sends no secret. It takes `--remote-kitbag PATH` and `--remote-download` like apply;
`--home` and `KITBAG_HOME` are never passed to the host.

Which kitbag runs on the host: `--remote-kitbag PATH` if you give one; otherwise `kitbag` on its
`PATH`, or in `~/.local/bin`, `~/.cargo/bin` (where `install.sh` and `cargo install` put it,
though a non-interactive ssh shell often lacks them on `PATH`) or `~/.local/share/kitbag/bin`
(where a `--remote-download` copy is kept, below). If there is none, kitbag stops and
says so. Only with `--remote-download` does it fetch this version's release (the same
`kitbag-<target>.tar.gz` that `install.sh` uses, for the host's OS and CPU) onto the host, check it
against the published `kitbag-<target>.sha256` and unpack and run it only if they match (a missing,
malformed or mismatching checksum stops it). Once it has been verified and has run
`--version` there, it is kept at `~/.local/share/kitbag/bin/kitbag` (mode 0755; nothing is written
there if any check fails), so a later `undo --remote` or `apply --remote` finds it without the flag;
the rest of the download and the copied profile are deleted. The download runs on the host and needs `curl` or `wget`,
`tar` and `sha256sum` or `shasum` there.

**Windows hosts.** The host may also run Windows with OpenSSH Server. kitbag first sends
`echo kitbag-remote:os=%OS%\$env:OS`, which tells Windows apart whatever the host's
`DefaultShell` is (`cmd.exe`, PowerShell, or Git Bash, where `uname` decides); a Windows host then
never gets a POSIX script. Every command there is `powershell.exe -NoProfile -NonInteractive
-ExecutionPolicy Bypass -EncodedCommand <Base64 UTF-16LE>` (the probe and download scripts follow
on stdin), values go in only as PowerShell single-quoted literals, and the host's kitbag and
`tar.exe` are started with a command line kitbag quotes itself, so no shell re-reads an argument.
The profile is unpacked with Windows' own `tar.exe` (Windows 10 or later) into
`%TEMP%\kitbag-remote.*`, removed afterwards. kitbag is found at `--remote-kitbag`, else
`kitbag.exe` on `PATH`, `%LOCALAPPDATA%\kitbag\bin\kitbag.exe` (where `install.ps1` puts it) or
`%USERPROFILE%\.cargo\bin\kitbag.exe`. `--remote-download` fetches
`kitbag-<x86_64|aarch64>-pc-windows-msvc.zip` and its `.sha256` with PowerShell, refuses a
missing, malformed or mismatching checksum before unpacking, and once the unpacked `kitbag.exe` has
run `--version` keeps it at `%LOCALAPPDATA%\kitbag\bin\kitbag.exe`, replacing it atomically as
`install.ps1` does. On a Windows host `~/` in `--remote-kitbag`, `--remote-project` and
`--remote-secrets-*` means `%USERPROFILE%`. kitbag itself may run on Windows too, with OpenSSH's
`ssh` on `PATH`.

What is sent, and what is not:

- The profile's files, except `.git`, `.env` and `.env.*` files, `secrets.age` and symlinks. No resolved
  secret ever leaves this machine: the profile holds `${VAR}` references, the host's kitbag
  resolves them from the host's own environment (so set the variables there; `--secrets never`
  keeps them as references in the tools that can't read them), and a profile that holds what looks
  like a literal secret is refused (nothing is sent; replace it with a `${VAR}` reference). There is
  no option to send values.
- Only the host name given to `--remote` reaches `ssh`; one starting with `-` is refused.

**Secrets bundles on the host.** `--secrets-from` names a file on this machine, so it is refused
with `--remote`: nothing is decrypted here, and no passphrase, key or value is sent. Instead, let the
host's kitbag open a bundle **on the host**, with the host's own key or passphrase file:

```sh
# A secrets.age already on the host, opened there with an identity file there:
kitbag apply ~/dotagents --remote you@devbox --to claude-desktop \
  --remote-secrets-from '~/vault/secrets.age' --remote-secrets-identity '~/.config/kitbag/id.txt'
```

- `--remote-secrets-from HOST_PATH` is the path of a `secrets.age` on the host; the host's
  kitbag runs `apply --secrets-from` (or `diff --secrets-from`) on it, so it behaves exactly as
  there: values go only into tools that can't read env references, never into the plan, the diff
  or the host's undo records, and the plan and diff printed here show them masked.
- `--remote-secrets-identity HOST_PATH` (repeatable) or `--remote-secrets-passphrase-file
  HOST_PATH` says how the host opens it; one is required, as there is no terminal there to ask.
  These are paths on the host: kitbag never reads them here, and only the paths (shell-quoted;
  a quoted `~/` means the host's home) go over ssh. An identity file on the host is the
  recommended way.
- `--remote-include-secrets-age` also copies the profile's own `secrets.age` with the profile,
  and opens that copy on the host. Only an age-encrypted regular file is sent; the run is
  refused (nothing sent) when it is missing or not age-encrypted, when a plaintext secrets file
  sits next to it, or when the profile holds what looks like an age identity or private key.
  The passphrase or identity is never copied, so the host still needs its own
  `--remote-secrets-identity` or `--remote-secrets-passphrase-file`. Encrypt a bundle you send
  this way to the host's key (`capture --include secrets --secrets-recipient` or `secrets rotate
  --new-secrets-recipient`) rather than to a passphrase, and do not copy passphrase files to the
  host. The copy is removed with the rest of the temporary directory. Without this flag,
  `secrets.age` stays behind as before.

Project scope and workspaces: `--remote-project HOST_PATH` applies at project scope under a path
**on the host**, as `kitbag apply --project HOST_PATH` does there. `--project` and `--scope project`
name a path on this machine, so they are still refused with `--remote` (the message points here);
kitbag never sends your local working directory. `HOST_PATH` is quoted for the host's shell; `~/`
means the host's home, and a value that starts with `-` is refused before `ssh` runs.

```sh
# VS Code Remote-SSH: the folder you opened on the host
kitbag apply ~/dotagents --remote you@devbox --to claude-code --remote-project ~/src/myapp
# kitbag runs inside a default devcontainer you can ssh into: the workspace is
# bind-mounted at /workspaces/<folder-name> unless devcontainer.json sets
# workspaceFolder / workspaceMount, so pass whatever path it has there
kitbag apply ~/dotagents --remote you@devcontainer --to claude-code --remote-project /workspaces/myapp
```

kitbag does not detect or enter containers; `--remote` reaches whatever the `ssh` destination
reaches. `kitbag undo --remote` reverts a project-scope apply too (the host's state directory is
the same). The host's own default home and state directory are used.

**From a git URL.** The source may also be a git URL (with `--path`, `@ref`, `--require-pin` and
`--allow-insecure-source` as for a local apply). kitbag fetches it on this machine, then copies the
checkout as above (no `.git`); the host's kitbag is told the copy is that git source, so it is
untrusted there exactly as it would be here: hooks, executable bits, risky settings and MCP servers
need the same `--trust-source` (or `--allow-risky-settings`, `--allow-git-mcp`, `--apply-hooks`),
and a secrets bundle is never taken from a git source (`--remote-secrets-from` and
`--remote-include-secrets-age` are refused). The host's history and records hold the git URL and
the commit, not the temporary directory, so `kitbag status URL@COMMIT` and `sync` there can compare
against it. (A directory source is still recorded under its local path.)

Limits of this first version: `--home` and
`KITBAG_HOME` only affect this machine (on a Windows host as on any other) and are never sent to the host. Sending secret
values is not offered: `--secrets-from` is refused with `--remote`, and a `secrets.age` (unless
`--remote-include-secrets-age`, encrypted only) and anything named like a plaintext secrets file
at the top of the profile are not copied to the host.


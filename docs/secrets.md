# Secrets: the security model

[kitbag docs index](README.md) · [project README](../README.md)

## Secrets: the security model

1. **Capture redacts.** Values that look like credentials become `${ENV_VAR}` references, and
   capture prints each replacement (`mcp_servers.github.env.GITHUB_TOKEN -> ${GITHUB_TOKEN}`).
   A value counts as a credential if any of these hold:
   - it matches a known token format: GitHub, Anthropic, OpenAI, OpenRouter, xAI, Groq,
     Perplexity, Tavily, Firecrawl, Replicate, Supabase, Stripe, Slack, AWS, Google, GitLab,
     npm, PyPI, Hugging Face, Linear, Notion, Sentry, SendGrid, Shopify, DigitalOcean, JWTs,
     private keys, or passwords in URLs;
   - it sits under a secret-sounding name (`*_TOKEN`, `*_KEY`, `*PASSWORD`, `*_PASSPHRASE`,
     `*_SECRET_ID`, `*AUTH`, `Authorization`, or a header mentioning auth, key, token, secret,
     session or cookie), however short. Empty values, booleans, small numbers, file paths and
     `${VAR}` references don't count. Only the `${…}` spans of a value are exempt: in
     `Bearer tok ${X}` or `pw-${SUFFIX}`, the literal part is still checked;
   - it is a high-entropy opaque string.

   Redaction covers env values, headers, URL credentials (`user:pass@` and `:pass@`), query
   parameters and the literal fallback of `${VAR:-fallback}` (it becomes `${VAR}`). URLs are
   checked wherever they appear (`url`, args, `--flag=URL`, env values): tokens in the path
   (Slack and Discord webhooks, Zapier-style `/mcp/s/<token>/`, random-looking segments, and
   hex-only segments of 32 digits or more, except a full commit SHA of 40 or 64 digits after
   `commit`, `blob`, `tree` and the like) and a
   token used as the username (`https://<token>@host`) are replaced; `git@` or `bob@` stay. It also covers
   secrets passed through `args`, as in `--api-key=…`, `--token …`, `NAME=value` (e.g.
   `docker -e`), `Authorization: Bearer …` (e.g. `mcp-remote --header`) and URLs.
   Known token formats are also redacted from instructions, rules, commands and skill files,
   frontmatter included, and so are values given to secret-sounding names there
   (`DB_PASSWORD=…`, `X-Api-Key: …`, `--token …`, `Bearer …`). Claude Code permission rules
   in `settings.json` get the same treatment; a rule with a redacted part is not applied back.
   Settings values under a secret-sounding name are redacted at any depth (`ui.apiToken`). In
   skill scripts and config files (anything but prose such as `.md`), a quoted value given to
   a secret-sounding name (`export DB_PASSWORD="…"`, `api_key = '…'`) is redacted however it
   looks; a skill file that is JSON (under any extension, comments allowed) or a config format
   (`.toml`, `.yaml`, `.ini`, `.env`, `.cnf`, `.tfvars` …) holding such a value is left out of the
   profile, with a warning.
   In free text, secret-named query values and webhook path tokens are replaced too.
   There, a token becomes `[REDACTED:<kind>]`, and in a URL only the password is replaced
   (`postgres://admin:[REDACTED]@db/app`), so the Markdown around it survives. Placeholder
   passwords in documentation examples (`user:pass@`, `:password@`, `:<password>@`,
   `:${DB_PASSWORD}@`, `:xxx@`) are left alone.
   Credential files inside skills are left out of the profile with a warning. This covers
   key files, `credentials.json`, `.env`, JSON/TOML/YAML files with secret-named values, and
   binaries containing tokens. Symbolic links inside a skill are followed only when they
   stay inside that skill, so a link such as `etc -> /etc`, `aws -> ~/.aws` or `up -> ..`
   is skipped with a warning. A skill directory that is itself a link (say into a git
   checkout) works as usual.
   Two servers with different secrets under the same key get separate variables
   (`API_KEY`, `MONGO_API_KEY`), and identical secrets share one. Two different secrets
   that would get the same name, in one server or across servers, get a numbered one
   (`API_KEY_2`) instead of sharing it.
2. **The profile is checked before it is written.** If anything still looks like a credential
   (the same checks as capture), kitbag refuses to write the profile at all. `kitbag doctor`
   runs the same check on any profile.
3. **Apply prefers references.** Tools that expand env vars get references in their own syntax,
   so the secret never touches disk. Codex gets `env_vars`, `bearer_token_env_var` and
   `env_http_headers`, which read from the environment at runtime.
4. **Resolution is a last resort, and visible.** Some values have nowhere to go but the file,
   such as anything for Claude Desktop, or a Codex env var whose name differs from its source.
   kitbag resolves those from your environment at apply time (or from the bundle of
   `--secrets-from`, item 6) and warns per field. The value is
   masked as `••••••••` in every diff. Diffs also mask what already looks like a credential
   in your existing files: known token formats, private keys that span several lines,
   passwords in URLs, `Bearer …`, JSON and TOML values (double- or single-quoted) under a
   secret-sounding name, a `"--token", "…"` or `"--token=…"` pair, also when the value sits
   on the next line as in a pretty-printed `args` array, a quoted random-looking value
   whatever it is called (a long mix of letters and digits, as capture redacts from MCP
   servers), and whatever capture would redact from free text. Ordinary values such as
   model names, package names, paths and UUIDs are shown as they are, and so are, unless
   they sit under a secret-sounding name, all-hex values (checksums, commit hashes, Mongo
   ObjectIds), image digests (`ghcr.io/acme/server@sha256:…`) and ULIDs. New files
   containing resolved values are created `0600`.
   `--secrets never` keeps the `${VAR}` placeholder instead. It is the default for profiles
   from git sources, so your environment is never resolved into servers someone else defined
   unless you pass `--secrets resolve` (or `--trust-source`). Unset variables are reported and
   left as placeholders.
5. **Profiles from git are untrusted input.** kitbag rejects symlinks inside a profile, both
   files and directories, including a `--path` sub-directory. A symlink could otherwise copy
   files such as `~/.ssh/id_rsa` into a tool's config. Profile text can't break out of its
   managed block, because kitbag markers inside content are neutralised. It rejects path
   tricks in names and sub-directories, applies only allow-listed settings, and lists every
   MCP server it adds or changes before you confirm: the command and arguments it runs, or
   the URL it connects to, and the names of the env vars and headers it sets, with anything
   in them that looks like a secret masked. Servers already in place and unchanged are not
   listed. From a git source, those servers are only applied when you opt in with
   `--allow-git-mcp`. A git source never supplies a secrets bundle: a `secrets.age` in a
   checkout is not read, and `--secrets-from` is refused for it.
6. **An opt-in encrypted secrets bundle: `secrets.age`.** A bare capture never writes a secret
   value. `kitbag capture --include secrets` additionally writes the values it just redacted
   (the literals in MCP env, headers, args and URLs, and a literal OAuth `client_secret`, which
   a bare capture leaves out of the profile) to **one** file next to `kitbag.toml`, encrypted with
   [age](https://age-encryption.org) (the format `rage` also reads): a map of `${VAR}` name to
   value, plus where capture found each. `kitbag.toml` keeps only the `${VAR}` references, and no
   plaintext copy (`secrets.json`, `secrets.toml`, a temporary file) is ever written.
   ```sh
   kitbag capture -o ~/dotagents --include secrets --secrets-passphrase-file ~/.kitbag-pass
   kitbag capture -o ~/dotagents --include secrets --secrets-recipient age1ql3z7hjy...
   kitbag secrets list ~/dotagents --secrets-passphrase-file ~/.kitbag-pass   # names only
   kitbag secrets set NEW_TOKEN ~/dotagents --value-file ~/new-token.txt \
     --secrets-passphrase-file ~/.kitbag-pass
   kitbag secrets rotate ~/dotagents --secrets-passphrase-file ~/.kitbag-pass \
     --new-secrets-passphrase-file ~/.kitbag-pass-2
   kitbag apply ~/dotagents --to cursor --secrets-from ~/dotagents/secrets.age \
     --secrets-passphrase-file ~/.kitbag-pass
   ```
   - **Encryption** is age's own: a passphrase (age's scrypt), or public keys (`age1...`, SSH
     `ssh-ed25519` / `ssh-rsa`, or a file of them, one per line; repeat `--secrets-recipient`).
     age doesn't mix a passphrase with keys, so kitbag refuses both together. With neither flag a
     terminal is asked for a passphrase twice; without a terminal capture stops before writing
     anything. To open it: `--secrets-passphrase-file`, or `--secrets-identity` with an age
     identity file or an unprotected SSH private key (passphrase-protected SSH keys aren't
     supported yet), or a terminal prompt. A passphrase is never taken from the command line, and
     is never printed.
   - **Where it goes.** `secrets.age` is written `0600` on Unix (on Windows it keeps the access
     of the folder it is in), and kitbag adds it to the profile's `.gitignore`, creating one if
     needed. Keeping it out of git stays the default; committing it is opt-in with
     `kitbag secrets commit` (below). Capturing again with `--force` and
     `--include secrets` replaces it; a bare re-capture leaves it as it is.
   - **Memory only.** Values are in memory only while a bundle is sealed or opened (zeroed on
     drop, and printed as `<redacted>` by every `Debug`). `apply --secrets-from PATH` decrypts
     the bundle and says which of the profile's variables it holds. Tools that read env
     references keep getting `${VAR}` references (in their own syntax), never a value from the
     bundle, and you set those variables in your environment. **Only where a value already has
     to be written because the tool can't read env references** (the "resolved value" rows of
     the table under [Targets](targets.md#targets): Claude Desktop, Antigravity, Zed, Cline,
     the Codex fields it can't read from the environment, and Continue's `command`, `cwd`,
     `url` and headers) does a variable the bundle holds take its value from the bundle; one it
     doesn't hold comes from your environment as before. Each such field is named in a warning
     and masked in the diff, the file is written `0600` on Unix, and `--secrets never` still
     keeps the placeholder. No value goes into the plan, the diff, the output, a log, or the
     state directory.
   - **The undo rule for those files.** A backup is only ever of what a file held *before* the
     apply. If it held no bundle value then, it is backed up as usual, and `kitbag undo` puts
     that content back (without the value). If it already holds one (a re-apply), it is written
     **outside the undo record**: no backup and no entry, like the MCP OAuth token store, the
     plan says so, and `kitbag undo` leaves that file as it is (re-apply, or edit it by hand).
     kitbag remembers such files by path only (`bundle-files.json` in the state directory), so
     a later apply without `--secrets-from` or with `--secrets never` doesn't back one up either;
     a path is forgotten when undo puts back its content from before the value, or when kitbag
     removes the file. The undo record keeps only a SHA-256 of each file as written, never its
     content.
   - `--secrets-from` is a local file only: it is refused for a git source (a profile you didn't
     write could name any variable) and with `--remote` (nothing is sent to the host). A bundle
     can be opened **on** the host instead, with `--remote-secrets-from` (see
     [Applying on a remote host over SSH](remote.md#applying-on-a-remote-host-over-ssh)). `kitbag diff`
     takes `--secrets-from` too and shows the bundle's values masked.
   - **`kitbag secrets list [FILE|DIR]`** prints variable names and capture locations, and any
     MCP OAuth token store by tool and path, never values.
   - **`kitbag secrets set NAME [FILE|DIR] --value-file PATH`** adds a variable, or replaces
     its value (a replaced one keeps where capture found it). The value comes only from
     `--value-file` (`-` is stdin; one trailing newline is dropped), never from the command
     line, and is never printed. An existing bundle is opened with `--secrets-passphrase-file`
     or `--secrets-identity` and written back the same way: a passphrase bundle with the same
     passphrase, a key bundle to the keys you give again with `--secrets-recipient`. A missing
     bundle is created, encrypted to `--secrets-passphrase-file` or `--secrets-recipient`
     (`0600`, and listed in the `.gitignore` of a profile directory). Every other variable and
     token store stays.
   - **`kitbag secrets rotate [FILE|DIR]`** changes only the encryption: it opens the bundle with
     the current `--secrets-passphrase-file` / `--secrets-identity` and writes the same variables
     and token stores encrypted to `--new-secrets-passphrase-file` or `--new-secrets-recipient`
     (one of them is required, never both, and a new passphrase must differ from the old one).
   - **`kitbag secrets commit [FILE|DIR]`** is the opt-in way to keep the already encrypted
     `secrets.age` in git (capture never does it, and never commits). It refuses a missing file, a
     file that isn't age-encrypted, a git URL, and a profile directory holding a plaintext secrets
     file (`.env`, `secrets.json` ...); it never stages a passphrase file, identity file or any
     sidecar. **Recommended: encrypt to keys** (`--secrets-recipient`, or `kitbag secrets rotate
     --new-secrets-recipient KEY`): only a holder of a matching identity can open it. For such a
     bundle it removes kitbag's `secrets.age` line from `.gitignore` (every other line stays) and,
     if the directory is a git repository, runs `git add` on `secrets.age` and `.gitignore` only,
     then prints the `git commit` to run; with no repository it skips `git add` and says so.
     Running it again once the file is tracked does nothing. **A passphrase-encrypted bundle
     gets a loud warning**: anyone who gets the repository (a clone, a backup, its history) can
     attack the passphrase offline. It is refused unless you also pass `--allow-passphrase-commit`
     (`--yes` doesn't count), and the warning is printed even then. Like the other `secrets`
     commands it writes no undo record and has no `--remote`.
   - Both `set` and `rotate` write the new ciphertext to a temporary file in the same directory and rename it over
     the old one, so a failure leaves the bundle as it was and no plaintext file, backup or
     sidecar is ever written. They work on a file on this machine only (a git URL is refused),
     have no `--remote`, and write no undo record.
   - **`kitbag doctor SOURCE`** fails when the profile directory holds a plaintext secrets file
     (`secrets.json`, `secrets.toml`, `secrets.decrypted`, `.env` ...), when `secrets.age` isn't an
     age file, or when `kitbag.toml` itself holds a literal secret, and warns when a git
     repository neither ignores nor tracks `secrets.age`. A tracked, age-encrypted `secrets.age`
     (the `secrets commit` opt-in) isn't nagged about, except for a warning when it is passphrase
     encrypted; a tracked file that isn't age-encrypted still fails.
   - **Left as follow-ups, so #9 can close:** an OS keychain or helper is a dated skip (2026-11-27): official docs name none
     kitbag should write. Gemini CLI's MCP OAuth token file is carried (#18, see
     [MCP OAuth tokens in the secrets bundle](profile-format.md#mcp-oauth-tokens-in-the-secrets-bundle)); other
     tools' tokens are not.
   - **Skipped on purpose (checked 2026-11-27).** kitbag doesn't read the OS keychain, shell
     profiles, or tools' undocumented auth files (Codex's `~/.codex/auth.json`, Hermes's `.env`
     and `auth.json`, the Claude Code and Cursor sign-ins): only values it already redacts from
     the configs it captures go in the bundle.


# Editor extensions and settings

[kitbag docs index](README.md) · [project README](../README.md)

## Editor extensions, AI settings and AI keybindings: `[editor.vscode]`, `[editor.zed]`

An optional `[editor.<id>]` section carries a small, allow-listed slice of an editor: extension
ids, a few AI settings, and a few AI keybindings. It is not an editor sync (no theme, font,
window, tab or format-on-save settings, no snippets, no Settings Sync, no `settings.json` dump);
the editors have Settings Sync for that. Everything below was read from the official docs on
2026-11-27; what those docs don't name is not carried.

```toml
[editor.vscode]
extensions = ["Continue.continue", "saoudrizwan.claude-dev"]   # exact publisher.extension, optional @version

[editor.vscode.settings]
"chat.agent.enabled" = true
"github.copilot.enable" = { "*" = true, markdown = false }

[[editor.zed.keybindings]]
context = "Workspace"                                          # optional, as in keymap.json
bindings = { "ctrl-alt-a" = "agent::Toggle" }
```

`kitbag capture --from vscode` reads the AI keys of `User/settings.json` and runs
`code --list-extensions`; `kitbag capture --from zed` reads the AI bindings of `keymap.json`.
`apply --to vscode` merges the settings into the existing JSONC file (comments and your other keys
stay), and `apply --to zed` appends the bindings as a block at the end of `keymap.json` (Zed lets
the later binding win; a binding the file already has is not repeated, and one it binds
differently is noted). Both are idempotent, and `kitbag undo` restores the files.

**VS Code, default profile at user scope; workspace settings at project scope.** At user scope the
settings go to `User/settings.json` (`%APPDATA%\Code\User` on Windows,
`~/Library/Application Support/Code/User` on macOS, `~/.config/Code/User` on Linux).
`User/profiles/<id>/` is never written: VS Code's profiles page says how to see the active profile
in the UI but gives no way for a program to tell, so kitbag doesn't guess. With `--project`, the
same allow-listed settings (and no others) are captured from and merged into the project's
`.vscode/settings.json` (the directory is created if needed); `User/settings.json` is not written
then, and `.vscode/settings.json` is not written at user scope. Extensions stay a user-level
`code --install-extension` concern: none is listed or installed at project scope. `code
--user-data-dir` and portable mode are not followed.

**What is carried.**

- Extensions (`code --install-extension publisher.extension[@version]`), by the exact id each
  extension's own official page publishes, matched without regard to case and never rewritten
  (and never switched between the Microsoft Marketplace and Open VSX, or installed from a VSIX
  path or a link):
  `Continue.continue` ([docs.continue.dev](https://docs.continue.dev/ide-extensions/install)),
  `saoudrizwan.claude-dev` for Cline ([cline.bot/install](https://cline.bot/install)) and
  `RooVeterinaryInc.roo-cline` for Roo Code
  ([Roo Code docs](https://roocodeinc.github.io/Roo-Code/getting-started/installing)).
  The ids of GitHub Copilot's extensions are **not** carried: no official GitHub or VS Code page
  I could find publishes a `publisher.extension` id for them (UNVERIFIED which ids are current),
  so they are a documented skip.
- Settings, from VS Code's [AI settings reference](https://code.visualstudio.com/docs/copilot/reference/copilot-settings),
  with the type shown there (a value of another type is refused): `chat.agent.enabled`,
  `chat.agent.maxRequests` (1 to 1000), `chat.checkpoints.enabled`, `chat.commandCenter.enabled`,
  `chat.disableAIFeatures`, `chat.useAgentSkills`, `chat.useAgentsMdFile`, `chat.useClaudeMdFile`,
  `github.copilot.editor.enableCodeActions`, `github.copilot.enable` (language id = true/false),
  `github.copilot.nextEditSuggestions.enabled` and
  `github.copilot.chat.codeGeneration.useInstructionFiles`. All are booleans, a count or a map of
  booleans, so no value can hold a token. Nothing flagged Experimental or Preview there, and none
  of the auto-approve, terminal, sandbox, endpoint or model keys.
- Zed keybindings, from [Zed's keybindings docs](https://zed.dev/docs/key-bindings): only plain
  string actions (no arguments) that [Zed's action list](https://zed.dev/docs/all-actions) names:
  `agent::AddSelectionToThread`, `agent::CycleFavoriteModels`, `agent::ExpandMessageEditor`,
  `agent::Keep`, `agent::KeepAll`, `agent::NewThread`, `agent::OpenAgentDiff`, `agent::Reject`,
  `agent::RejectAll`, `agent::Toggle`, `agent::ToggleFocus`, `agent::ToggleModelSelector`,
  `agent::ToggleNewThreadMenu`, `agent::ToggleProfileSelector`, `agent::ToggleThinkingMode`,
  `agent::UndoLastReject` and `assistant::InlineAssist`. Not the actions that approve a tool call
  (`agent::AllowAlways`, `agent::AllowOnce`), not bindings with arguments, not the rest of your
  keymap. Zed's extensions stay in `[plugins.zed]` and its agent settings in `[settings.zed]`;
  `[editor.zed]` refuses `extensions` and `settings` rather than repeat them.

**Extensions run code.** Every plan lists each extension as `publisher.extension` (with its
version when the profile pins one) and whether it is already installed, will be installed, or
can't be because `code` is not on `PATH` (a warning; nothing is called installed). Only extensions
that are not installed yet are installed, after the files are written, and only once you
confirm (or pass `--yes`); `--dry-run` and `diff` install nothing. From a git source no extension
is installed without `--trust-source` (the settings are plain data and still apply), and the plan
names each one withheld. `inspect` lists them among what a profile runs. An id that isn't on the
list above is dropped with a note, so a hand-written profile can't install anything else.

**Undo restores `settings.json` and `keymap.json`, and uninstalls the extensions that apply
installed.** kitbag records, on the apply's transaction, each extension it newly and successfully
installed, and `kitbag undo` runs `code --uninstall-extension` for exactly those. One you already
had, one that failed to install, one withheld by `--trust-source` and one skipped (no `code`, or
you declined) is never recorded, so undo never removes it. If `code` is not on `PATH` or the
uninstall fails, undo says so, leaves that extension installed and still restores the files; one you
already uninstalled yourself is fine. Transactions recorded by older versions have no list, so
their undo uninstalls nothing.
`--home` redirects the files but not `code`: `code` lists and installs for whoever runs kitbag.

**Not carried, and why** (official docs checked 2026-11-27):

- VS Code's `keybindings.json`: its [keybindings page](https://code.visualstudio.com/docs/configure/keybindings)
  describes the file, the evaluation order and the `-command` removal syntax but names no path
  for it (the profiles page only says profiles are stored "similar to your user settings and
  keyboard shortcuts"), so kitbag doesn't write there.
- Cursor's editor: [Cursor's VS Code migration page](https://cursor.com/docs/configuration/migrations/vscode)
  describes an import of extensions, themes, settings and keybindings, and names no `settings.json`
  or `keybindings.json` path and no `cursor --install-extension` / `--list-extensions`. Skipped
  (the Cursor Agent CLI's own settings are `[settings.cursor]`). `state.vscdb` is never read.
- Windsurf: its docs now redirect to Devin Desktop's, which name no editor settings path and no
  extension command, and say extensions can't be installed through any marketplace on Devin Desktop. Skipped;
  Devin folders are not written (see #20).
- VSCodium: its [site](https://vscodium.com/) names no settings path, keybindings path or
  `codium` command. VS Code Insiders: the profiles page says only that its folder is
  `Code - Insiders` (profiles location), not its settings or command, so it is skipped too.
- Non-default profiles (`User/profiles/<id>/`), Zed's project
  keymap (Zed's keybindings docs, checked 2026-11-27, name only the user file
  `~/.config/zed/keymap.json` / `%APPDATA%\Zed\keymap.json`, not a project keymap),
  Continue as an editor contribution beyond its extension id, and the Experimental
  `chat.plugins.marketplaces` / `chat.pluginLocations` (#12) are left alone.


# Launch Claude Code

Launch Claude Code (⇧⌘L, File menu, the toolbar's trailing button, the palette) opens the terminal app from
Settings → Claude Code in the open project (the home folder without one), with Claude Code on the open profile.
Everything lives in `src-tauri/src/terminal/`.

## The command

`terminal::commands` registers `claude:launch` on the bus. It builds a `LaunchRequest` from the selection
(`project`, `config_dir`: the profile's `CLAUDE_CONFIG_DIR`, `None` for the Default profile) and the settings'
`terminal`, hands it to `AppState::terminal` and emits `claude_launched` with a `LaunchOutcome { ok, message }`;
the main window shows it as a toast (`src/shell/useClaudeLaunched.ts`), so a menu item, the key, the palette and
the toolbar report the same way. A failure is reported there and logged, not returned to the bus;
`launch_and_announce` also returns it, so `claude-manager launch` prints the message or exits 1 with the reason
([cli.md](cli.md)).

The command is enabled while `TerminalLauncher::unavailable` is `None`; `SystemTerminal` says why not when
`connectors::find_claude` finds no `claude` (the lookup `ClaudeCli` uses). The toolbar asks the same through
`launch_unavailable` (read again on `environment_changed`) and shows the reason in its tooltip while off.

## The script

`SystemTerminal` writes `script::launch_script` to a `.command` file (mode 0700) in a private folder
(`$TMPDIR/<identifier>/launch`, 0700) and opens it with `open -a <App> <script>` (`open_args`); Ghostty runs it
with `open -na Ghostty --args -e <script>`. Scripts older than an hour that never ran are deleted with the next
launch. The script:

1. deletes itself (`rm -f "$0"`);
2. unsets what a parent Claude session passes down: `ANTHROPIC_*`, `CLAUDE_*`, `ENABLE_CLAUDEAI_*` and
   `CLAUDECODE` (`script::is_inherited`; the same variables are removed from `open`'s environment);
3. changes into the folder (`|| exit 1`);
4. runs `claude` in the owner's login shell through `env CLAUDE_CONFIG_DIR=<dir>` or, for the Default profile,
   `env -u CLAUDE_CONFIG_DIR`, so a value set in the shell's profile can't win;
5. leaves that shell open when Claude Code ends.

Every path is single-quoted (`script::quote`), so spaces, quotes and newlines in a path stay one argument.

## Settings

`settings.json` keeps `terminal` (`terminal`, `iterm`, `ghostty`, `warp`; default Terminal, an unknown value loads
as Terminal). Settings → Claude Code (`src/settings/ClaudeCodePage.tsx`) offers the apps as a segmented control;
`list_terminals` says which are installed (`Terminal.app`, `iTerm.app`, `Ghostty.app`, `Warp.app` in
`/Applications`, `~/Applications`, `/System/Applications/Utilities` or `/Applications/Utilities`), and one that
isn't is off unless it is the chosen one. The same page holds Claude Code's core share (`coreTokens`) as a
number field, saved on Enter or blur; Rust's limit shows below it.

## Debug build

The debug build records each request instead (`test_support::fakes::RecordingLauncher`, one JSON line in
`launches.jsonl` in the data folder) and its toast says so; `CLAUDE_MANAGER_REAL_LAUNCH=1` opens a real terminal.
`scripts/dev/e2e.sh` clicks the toolbar button twice.

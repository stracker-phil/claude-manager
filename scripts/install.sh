#!/bin/zsh
# Installs the release build as the one Claude Manager of this machine: ~/Applications/Claude Manager.app links to
# it and the `claude-manager` command links through that app. A running release app restarts on it, its window
# shown or hidden as before; a running debug app is left alone.
# `bun run release` ends here; debug builds are never installed (scripts/dev/launch.sh runs them by path).
# A ~/.local/bin/claude-manager that isn't this script's link stays unless
# `scripts/install.sh --replace-cli`.
set -e
REPLACE_CLI=
[[ "$1" == --replace-cli ]] && REPLACE_CLI=1
ROOT=$(cd "$(dirname "$0")/.." && pwd)
APP="$ROOT/src-tauri/target/release/bundle/macos/Claude Manager.app"
[[ -d "$APP" ]] || { echo "Not found: $APP (run 'bun run release')"; exit 1; }
LINK="$HOME/Applications/Claude Manager.app"
BIN="$LINK/Contents/MacOS/claude-manager"
CLI="$HOME/.local/bin/claude-manager"

source "$ROOT/scripts/app-pids.sh"
running() { app_pids "$APP/Contents/MacOS/claude-manager" >/dev/null; }
# Re-signing a running app's files can get it killed, so it quits first; a hidden window stays hidden.
if running; then
  WAS_RUNNING=1
  OPEN_ARGS=()
  "$APP/Contents/MacOS/claude-manager" status --json 2>/dev/null | grep -q '"windowVisible": *false' \
    && OPEN_ARGS=(--args --hidden)
  "$ROOT/scripts/stop-app.sh" "$APP/Contents/MacOS/claude-manager"
fi
"$ROOT/scripts/sign-app.sh" "$APP" com.philippstracker.claude-manager

mkdir -p "$HOME/Applications" "$HOME/.local/bin"
ln -sfn "$APP" "$LINK"
echo "Installed the release build as ~/Applications/Claude Manager.app"
if [[ ! -e "$CLI" && ! -L "$CLI" ]] || [[ "$(readlink "$CLI")" == "$BIN" ]] || [[ -n "$REPLACE_CLI" ]]; then
  ln -sfn "$BIN" "$CLI"
  echo "Linked ~/.local/bin/claude-manager"
else
  echo "Left ~/.local/bin/claude-manager alone (not this script's link); replace it with: scripts/install.sh --replace-cli"
fi

[[ -n "$WAS_RUNNING" ]] || exit 0
# Launch Services can refuse right after the old app quit (error -600), so try a few times.
for _ in {1..10}; do
  open -g "$LINK" "${OPEN_ARGS[@]}" 2>/dev/null || true
  sleep 1
  running && { echo "Restarted Claude Manager on the new release build"; exit 0; }
done
echo "Claude Manager did not start again; open it from ~/Applications" >&2
exit 1

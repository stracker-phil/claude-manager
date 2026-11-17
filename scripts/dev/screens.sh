#!/bin/zsh
# Captures the README screenshots in the Default, Dark and Light appearance from the debug app on a fresh demo
# world: screens.sh [dir] (default docs/screens). Reseeds the world, restarts the debug app at a fixed size,
# drives it with its own CLI and stores, puts the Appearance setting back and quits the app. The window stays in
# the background the whole time: the app draws each shot itself (screenshot.sh), so the frontmost app and the
# active Space never change. The demo world lives in the debug data folder under the home folder, so each shot
# shows the home folder as /Users/demo.
# Build first: bun run build:app.
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${1:-$ROOT/docs/screens}
HERE="$ROOT/scripts/dev"
BIN="$ROOT/src-tauri/target/debug/bundle/macos/Claude Manager (Debug).app/Contents/MacOS/claude-manager"
WORLD="$HOME/Library/Application Support/com.philippstracker.claude-manager.debug/demo-world"
mkdir -p "$OUT"

CLAUDE_MANAGER_WINDOW_FRAME="80,60,1440,900" "$HERE/launch.sh"
for _ in {1..60}; do sleep 0.5; "$BIN" status >/dev/null 2>&1 && break; done
trap '"$ROOT/scripts/stop-app.sh" "$BIN"' EXIT

js() { "$HERE/js.sh" "$1"; }
invoke() { js "window.__TAURI_INTERNALS__.invoke($1)"; }
click() { js "document.querySelector('$1')?.click()"; }
clickText() { js "[...document.querySelectorAll('$1')].find((e) => e.textContent.trim() === '$2')?.click()"; }
# Types into a field the way React sees it.
typeInto() {
  js "(() => { const e = document.querySelector('$1'); const proto = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(e, '$2'); e.dispatchEvent(new Event('input', { bubbles: true })); })()"
}
mode() { js "window.claudeManagerList.getState().setMode('$1')"; }
everything() { js "window.claudeManagerList.getState().selectSidebar({ kind: 'environment' })"; }
# The home folder in every text of the window, also as Claude Code's dashed project key.
HOME_DASHED=${HOME//\//-}
hideHome() {
  js "(() => { const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode())
      n.nodeValue = n.nodeValue.replaceAll('$HOME', '/Users/demo').replaceAll('$HOME_DASHED', '-Users-demo'); })()"
}
shot() {
  sleep 1.5
  js "document.querySelector('.list-row[aria-selected=true]')?.scrollIntoView({ block: 'center' })"
  hideHome
  sleep 0.3
  "$HERE/screenshot.sh" "$OUT/$1.png" "${@:2}"
  echo "$OUT/$1.png"
}
appearance() { invoke "'set_appearance', { appearance: '$1' }"; sleep 1; }

"$BIN" dev seed --yes >/dev/null
sleep 1
# The Appearance setting before the run, restored at the end.
BEFORE=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1])).get("appearance", "default"))' \
  "$WORLD/../settings.json" 2>/dev/null || echo default)
"$BIN" open "$WORLD/projects/northwind-notes" >/dev/null
sleep 2

for look in default dark light; do
  appearance $look
  # The environment: totals, the cost breakdown and what is worth a look.
  mode sources
  everything
  js "window.claudeManagerList.getState().select(null)"
  shot environment-$look
  # Sources: a skill with extra files, its detail and cost.
  "$BIN" item skill release notes >/dev/null
  shot sources-$look
  # Types: the agents of every source side by side.
  mode types
  everything
  "$BIN" item agent code reviewer >/dev/null
  shot types-$look
  # Files: the project's CLAUDE.md with its imports.
  everything
  "$BIN" file "$WORLD/projects/northwind-notes/CLAUDE.md" >/dev/null
  shot files-$look
  # What a new session starts with.
  mode sources
  clickText .sidebar-row "Session Preview"
  shot session-$look
done

# Editing a skill: a changed description, reviewed as a diff with its cost change.
everything
"$BIN" item skill meeting summary --edit >/dev/null
sleep 1
typeInto '.detail--editing textarea[aria-label="Description"]' 'Summarizes a meeting transcript into decisions, owners and next steps.'
sleep 0.5
clickText '.detail-strip__edit button' Save
shot review-light
clickText '.review-sheet button' "Back to Editor"
sleep 0.5
clickText '.detail-strip__edit button' Cancel
sleep 0.5
clickText '[role=alertdialog] button' Discard

# The Settings window on its Appearance page.
invoke "'run_command', { id: 'app:settings:appearance' }"
sleep 1
shot settings-light --window settings
appearance dark
shot settings-dark --window settings

appearance "$BEFORE"

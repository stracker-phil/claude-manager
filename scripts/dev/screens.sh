#!/bin/zsh
# Captures the README screenshots from the debug app on a fresh demo world: screens.sh [dir] (default docs/screens).
# Reseeds the world, restarts the debug app at a fixed size, drives it with its own CLI and stores, puts the
# Appearance setting back and quits the app. The window stays in the background the whole time: the app draws each
# shot itself (screenshot.sh), so the frontmost app and the active Space never change. Every part of the demo world
# lives under its home, which the app shows as ~ (ADR 0042), so the shots need no retouching.
# Build first: bun run build:app.
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${1:-$ROOT/docs/screens}
HERE="$ROOT/scripts/dev"
BIN="$ROOT/src-tauri/target/debug/bundle/macos/Claude Manager (Debug).app/Contents/MacOS/claude-manager"
DATA="$HOME/Library/Application Support/com.philippstracker.claude-manager.debug"
WORLD_HOME="$DATA/demo-world/home"
NORTHWIND="$WORLD_HOME/Projects/northwind-notes"
mkdir -p "$OUT"

CLAUDE_MANAGER_WINDOW_FRAME="80,60,1440,900" "$HERE/launch.sh"
for _ in {1..60}; do sleep 0.5; "$BIN" status >/dev/null 2>&1 && break; done
trap '"$ROOT/scripts/stop-app.sh" "$BIN"' EXIT

js() { "$HERE/js.sh" "$1"; }
invoke() { js "window.__TAURI_INTERNALS__.invoke($1)"; }
clickText() { js "[...document.querySelectorAll('$1')].find((e) => e.textContent.trim() === '$2')?.click()"; }
# Types into a field the way React sees it.
typeInto() {
  js "(() => { const e = document.querySelector('$1'); const proto = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(e, '$2'); e.dispatchEvent(new Event('input', { bubbles: true })); })()"
}
mode() { js "window.claudeManagerList.getState().setMode('$1')"; }
sidebar() { js "window.claudeManagerList.getState().selectSidebar({ kind: '$1' })"; }
shot() {
  sleep 1.5
  js "document.querySelector('.list-row[aria-selected=true]')?.scrollIntoView({ block: 'center' })"
  sleep 0.3
  "$HERE/screenshot.sh" "$OUT/$1.png" "${@:2}"
  echo "$OUT/$1.png"
}
appearance() { invoke "'set_appearance', { appearance: '$1' }"; sleep 1; }

"$BIN" dev seed --yes >/dev/null
sleep 1
# The Appearance setting before the run, restored at the end.
BEFORE=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1])).get("appearance", "default"))' \
  "$DATA/settings.json" 2>/dev/null || echo default)
"$BIN" open "$NORTHWIND" >/dev/null
sleep 2
appearance default

# The main window: a skill with extra files, its detail and cost beside everything the environment loads.
mode sources
sidebar all
"$BIN" item skill release notes >/dev/null
shot main

# The environment page: totals, context windows, what is worth a look and the cost tables.
sidebar environment
js "window.claudeManagerList.getState().select(null)"
sleep 1.5
js "document.querySelector('.overview section[aria-label=\"By source\"]')?.scrollIntoView({ block: 'start' })"
shot environment

# What a new session starts with, as text, source by source.
sidebar sessionPreview
shot session

# The project's CLAUDE.md in the Markdown editor, with its broken import underlined and warned about.
mode files
sidebar all
"$BIN" file "$NORTHWIND/CLAUDE.md" >/dev/null
sleep 1
clickText '.detail-strip__edit button' Edit
shot editor
clickText '.detail-strip__edit button' Cancel
sleep 0.5

# Editing a skill: a changed description, reviewed as a diff with its cost change.
mode sources
sidebar all
"$BIN" item skill meeting summary --edit >/dev/null
sleep 1
typeInto '.detail--editing textarea[aria-label="Description"]' 'Summarizes a meeting transcript into decisions, owners and next steps.'
sleep 0.5
clickText '.detail-strip__edit button' Save
shot review
clickText '.review-sheet button' "Back to Editor"
sleep 0.5
clickText '.detail-strip__edit button' Cancel
sleep 0.5
clickText '[role=alertdialog] button' Discard

# The same window in Dark, by type.
appearance dark
mode types
sidebar all
"$BIN" item agent code reviewer >/dev/null
shot types-dark

# The Settings window on its Appearance page.
appearance default
invoke "'run_command', { id: 'app:settings:appearance' }"
sleep 1
shot settings --window settings

appearance "$BEFORE"

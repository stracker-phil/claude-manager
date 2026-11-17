#!/bin/zsh
# Captures a window of the running debug app without bringing it forward: screenshot.sh <out.png> [--window <label> | --overlay]
# The app draws the window itself (`claude-manager dev snapshot`: WebKit's snapshot of the web view with the
# window's traffic lights and rounded corners), so it works while the window is covered or on another Space,
# and the frontmost app and the active Space never change. --window picks another window by label (settings);
# the default is the main window. --overlay captures the open overlay from the screen instead (the visible
# window on the highest level above normal windows), so that one must be on screen. The release app is never
# captured.
set -e
ROOT=${0:A:h:h:h}
BIN="$ROOT/src-tauri/target/debug/bundle/macos/Claude Manager (Debug).app/Contents/MacOS/claude-manager"
OUT=${1:?usage: screenshot.sh <out.png> [--window <label> | --overlay]}
case "${2:-}" in
  "") exec "$BIN" dev snapshot "$OUT" >/dev/null ;;
  --window) exec "$BIN" dev snapshot "$OUT" --window "${3:?--window needs a window label}" >/dev/null ;;
  --overlay) ;;
  *) echo "usage: screenshot.sh <out.png> [--window <label> | --overlay]" >&2; exit 2 ;;
esac

WID=$(swift - <<'SWIFT' 2>/dev/null
import CoreGraphics
let all = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
var best: (id: Int, layer: Int) = (0, 0)
for w in all where (w["kCGWindowOwnerName"] as? String) == "Claude Manager (Debug)" {
  let layer = w["kCGWindowLayer"] as? Int ?? 0
  if layer > best.layer, (w["kCGWindowAlpha"] as? Double ?? 0) > 0.5 {
    best = (w["kCGWindowNumber"] as! Int, layer)
  }
}
print(best.id)
SWIFT
)
[[ -n "$WID" && "$WID" != 0 ]] || { echo "No overlay of the debug app on screen" >&2; exit 1; }
screencapture -x -o -l "$WID" "$OUT"

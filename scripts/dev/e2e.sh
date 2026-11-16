#!/bin/zsh
# Checks that nothing jumps in the running debug app: each toggle runs twice; the frame keeps its rows while the
# toggle is on and is back where it was after the second run.
# Start the app first: bun run build:app && scripts/dev/launch.sh
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN="$ROOT/src-tauri/target/debug/bundle/macos/Claude Manager (Debug).app/Contents/MacOS/claude-manager"
LOG="${TMPDIR:-/tmp}/claude-manager-dev.log"
MARK="E2E-$(date +%s)-$$"
"$BIN" status >/dev/null 2>&1 || { echo "The debug app isn't running: scripts/dev/launch.sh"; exit 1; }
sleep 1

"$ROOT/scripts/dev/js.sh" "(async () => {
  const report = (text) => window.__TAURI_INTERNALS__.invoke('log_frontend_error', { message: '$MARK ' + text });
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const store = window.claudeManager;
  const box = (selector) => document.querySelector(selector)?.getBoundingClientRect() ?? null;
  const rect = (selector) => {
    const r = box(selector);
    return r && [r.x, r.y, r.width, r.height].map(Math.round).join(',');
  };
  const vertical = (selector) => {
    const r = box(selector);
    return r && [r.y, r.height].map(Math.round).join(',');
  };
  const parts = () => ({
    sidebar: rect('.sidebar'),
    toolbar: rect('.toolbar'),
    panel: rect('.content-panel'),
    listStrip: rect('.list-pane .pane__strip'),
    detailStrip: rect('.detail-pane .pane__strip'),
    status: rect('.status-bar'),
    toolbarRow: vertical('.toolbar'),
    panelRow: vertical('.content-panel'),
    statusRow: vertical('.status-bar'),
  });
  const drift = [];
  const compare = (step, before, after, names) => {
    for (const name of names) if (before[name] !== after[name]) drift.push(step + ': ' + name + ' ' + before[name] + ' -> ' + after[name]);
  };
  const toggleTwice = async (name, toggle, stay) => {
    const before = parts();
    toggle();
    await wait(400);
    compare(name + ' on', before, parts(), stay);
    toggle();
    await wait(400);
    compare(name + ' off', before, parts(), Object.keys(before));
  };
  try {
    if (!store) throw new Error('window.claudeManager is missing (build with bun run build:app)');
    await toggleTwice('sidebar', () => store.getState().toggleSidebar(), ['toolbarRow', 'panelRow', 'statusRow']);
    // The palette lies over the window: nothing under it moves.
    const palette = () => store.getState().setPaletteOpen(!store.getState().paletteOpen);
    await toggleTwice('palette', palette, Object.keys(parts()));
    report(drift.length === 0 ? 'OK' : 'DRIFT ' + drift.join(' | '));
  } catch (error) {
    report('ERROR ' + error);
  }
})()"

for _ in {1..30}; do
  sleep 0.5
  line=$(grep -a -o "$MARK [^\"]*" "$LOG" | head -1) && [[ -n "$line" ]] && break
done
result=${line#"$MARK "}
case "$result" in
  OK) echo "No drift"; exit 0 ;;
  "") echo "No result in $LOG"; exit 1 ;;
  *) echo "${result//' | '/$'\n'}"; exit 1 ;;
esac

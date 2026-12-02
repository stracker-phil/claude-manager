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
  const list = window.claudeManagerList;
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
    history: rect('.toolbar__history'),
    project: rect('.toolbar__project'),
    profile: rect('.toolbar__profile'),
    launch: rect('.toolbar__launch'),
    panel: rect('.content-panel'),
    listStrip: rect('.list-pane .pane__strip'),
    detailStrip: rect('.detail-pane .pane__strip'),
    status: rect('.status-bar'),
    modeSwitch: rect('.mode-switch'),
    search: rect('.search-field'),
    firstGroup: rect('.sidebar-section[role=\"group\"] .sidebar-row'),
    firstRow: rect('.list-row'),
    detailButtons: rect('.detail-strip'),
    detailHead: rect('.detail-head'),
    legend: rect('.cost-legend'),
    firstLegend: rect('.cost-legend__row'),
    layers: rect('.preview-layers'),
    firstLayer: rect('.layer-chip'),
    sessionList: rect('.session-list'),
    toolbarRow: vertical('.toolbar'),
    panelRow: vertical('.content-panel'),
    statusRow: vertical('.status-bar'),
  });
  // Sheets rise in and lists fade in: a measurement counts once two in a row agree, so nothing is measured
  // mid-animation.
  const settle = async (measure) => {
    // Finite animations first (a sheet's rise-in scales it); a spinner's endless one is left alone.
    const running = document.getAnimations().filter((a) => a.effect?.getComputedTiming().endTime !== Infinity);
    await Promise.race([Promise.all(running.map((a) => a.finished.catch(() => {}))), wait(2000)]);
    let last = measure();
    for (let i = 0; i < 40; i++) {
      await wait(60);
      const now = measure();
      if (now === last) return now;
      last = now;
    }
    return last;
  };
  const settledParts = async () => JSON.parse(await settle(() => JSON.stringify(parts())));
  const drift = [];
  const compare = (step, before, after, names) => {
    for (const name of names) if (before[name] !== after[name]) drift.push(step + ': ' + name + ' ' + before[name] + ' -> ' + after[name]);
  };
  // back: what must be where it was after the second run (default: everything).
  const toggleTwice = async (name, toggle, stay, back) => {
    const before = await settledParts();
    toggle();
    await wait(400);
    compare(name + ' on', before, await settledParts(), stay);
    toggle();
    await wait(400);
    compare(name + ' off', before, await settledParts(), back ?? Object.keys(before));
  };
  try {
    if (!store || !list) throw new Error('window.claudeManager is missing (build with bun run build:app)');
    const click = (selector) => () => {
      const element = document.querySelector(selector);
      if (!element) throw new Error('nothing matches ' + selector.replace(/\"/g, ''));
      element.click();
    };
    // A screenshot run may have left the sidebar hidden in ui.json.
    if (store.getState().sidebarHidden) {
      store.setState({ sidebarHidden: false });
      await wait(400);
    }
    // The app may restore Environment or Sessions, whose list pane has no item controls.
    if (list.getState().sidebar.kind !== 'all') {
      list.getState().selectSidebar({ kind: 'all' });
      await wait(800);
    }
    const frame = ['sidebar', 'toolbar', 'panel', 'listStrip', 'detailStrip', 'status', 'modeSwitch', 'search'];
    // An item stays selected throughout, so the detail is measured too.
    const readableRow = () => document.querySelector('.list-row[aria-label=\"Release notes\"]') ?? document.querySelector('.list-row:not(.list-row--folder)');
    const readItem = async () => {
      readableRow().click();
      await wait(800);
    };
    await readItem();
    // Each control is clicked twice: the frame stays while it is on, and everything is back after the second click.
    const modeButton = (label) => '.mode-switch button:nth-child(' + label + ')';
    await toggleTwice('types mode', () => document.querySelector(modeButton(list.getState().mode === 'types' ? 1 : 2)).click(), frame);
    await toggleTwice('files mode', () => document.querySelector(modeButton(list.getState().mode === 'files' ? 1 : 3)).click(), frame);
    await toggleTwice('every session only', click('.list-pane__strip [aria-label=\"Every Session Only\"]'), frame);
    await toggleTwice('search', click('.list-pane__strip button[aria-label=\"Search\"]'), frame.filter((part) => part !== 'search'));
    await toggleTwice('sort by cost', click('.list-pane__strip [aria-label=\"Sort by Cost\"]'), frame);
    await toggleTwice('sidebar group', () => {
      // A selected group goes back to All Items; otherwise the first group is selected.
      const allRow = [...document.querySelectorAll('.sidebar-row')].find((row) => row.textContent.startsWith('All '));
      const firstGroup = document.querySelector('.sidebar-section[role=\"group\"] .sidebar-row');
      (list.getState().sidebar.kind === 'group' ? allRow : firstGroup).click();
    }, [...frame, 'firstGroup'], Object.keys(parts()).filter((part) => part !== 'detailButtons' && part !== 'detailHead'));
    await toggleTwice('sidebar', () => store.getState().toggleSidebar(), ['toolbarRow', 'panelRow', 'statusRow']);
    // Reading an item: Show Source keeps the strip and the head in place; a row's menu lies over the window.
    await readItem();
    await toggleTwice('show source', click('.detail-strip [aria-label=\"Show Source\"]'), [...frame, 'detailButtons', 'detailHead']);
    // Editing: Edit and Cancel (no changes, so no question) keep the strip; Save opens the review over the window and
    // Back to Editor closes it.
    const editOrCancel = () => {
      const buttons = [...document.querySelectorAll('.detail-strip__edit button')];
      (buttons.find((b) => b.textContent === 'Cancel') ?? buttons.find((b) => b.textContent === 'Edit')).click();
    };
    list.getState().jumpToType('skill');
    await wait(800);
    document.querySelector('.list-row[aria-label=\"Meeting summary\"]').click();
    await wait(800);
    await toggleTwice('edit mode', editOrCancel, [...frame, 'detailButtons']);
    editOrCancel();
    await wait(600);
    const review = () => {
      const back = [...document.querySelectorAll('.review-sheet button')].find((b) => b.textContent === 'Back to Editor');
      (back ?? [...document.querySelectorAll('.detail-strip__edit button')].find((b) => b.textContent === 'Save')).click();
    };
    await toggleTwice('review', review, Object.keys(parts()));
    editOrCancel();
    await wait(400);
    const rowMenu = () => document.querySelector('[role=menu]')
      ? window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
      : readableRow().dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, clientX: 120, clientY: 200 }));
    await toggleTwice('row menu', rowMenu, Object.keys(parts()));
    // History: the sheet lies over the window and opens the same way twice.
    const history = () => document.querySelector('.history-sheet')
      ? [...document.querySelectorAll('.history-sheet button')].find((b) => b.textContent === 'Done').click()
      : document.querySelector('.detail-strip [aria-label=\"Show History\"]').click();
    await toggleTwice('history', history, Object.keys(parts()));
    const historySheets = [];
    for (const _ of [1, 2]) {
      history();
      await wait(600);
      historySheets.push(await settle(() => ['.history-sheet', '.history-sheet__body', '.history-sheet .sheet__actions'].map(rect).join(' ')));
      history();
      await wait(400);
    }
    if (historySheets[0] !== historySheets[1]) drift.push('history reopened: ' + historySheets.join(' -> '));
    // New Item: the sheet lies over the window and opens the same way twice; typing a name (the target line and the
    // errors come and go) moves none of its rows.
    const sheetOpen = () => !!document.querySelector('.operation-sheet');
    const newItem = () => sheetOpen()
      ? [...document.querySelectorAll('.operation-sheet button')].find((b) => b.textContent === 'Cancel').click()
      : window.__TAURI_INTERNALS__.invoke('run_command', { id: 'page:item.new' });
    await toggleTwice('new item', newItem, Object.keys(parts()));
    const sheetParts = () => ['.operation-sheet', '.operation-row:nth-child(3)', '.operation-sheet__target', '.operation-sheet .sheet__actions'].map(rect).join(' ');
    const openSheets = [];
    for (const _ of [1, 2]) {
      newItem();
      await wait(600);
      openSheets.push(await settle(sheetParts));
      newItem();
      await wait(400);
    }
    if (openSheets[0] !== openSheets[1]) drift.push('new item reopened: ' + openSheets.join(' -> '));
    newItem();
    await wait(600);
    const beforeTyping = await settle(sheetParts);
    const name = document.querySelector('.operation-sheet input[aria-label=\"Name\"]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(name, 'Not A Slug');
    name.dispatchEvent(new Event('input', { bubbles: true }));
    await wait(600);
    const afterTyping = await settle(sheetParts);
    if (afterTyping !== beforeTyping) drift.push('new item typing: ' + beforeTyping + ' -> ' + afterTyping);
    newItem();
    await wait(400);
    // The palette lies over the window: nothing under it moves, also when it opens as Go To (@) or the projects (:).
    const palette = (text) => () => store.getState().setPaletteOpen(!store.getState().paletteOpen, text);
    await toggleTwice('palette', palette(''), Object.keys(parts()));
    await toggleTwice('go to', palette('@'), Object.keys(parts()));
    await toggleTwice('projects', palette(':'), Object.keys(parts()));
    // The toolbar: the project pop-up's menu lies over the window; Back and Forward keep the frame and the toolbar.
    await toggleTwice('project menu', click('.toolbar__project'), Object.keys(parts()));
    // Launch Claude Code: the debug build records the launch (launches.jsonl) and shows a toast over the window.
    await toggleTwice('launch claude code', click('.toolbar [aria-label=\"Launch Claude Code\"]'), Object.keys(parts()));
    const rows = [...document.querySelectorAll('.list-row:not(.list-row--folder)')];
    rows[rows.length > 1 ? 1 : 0].click();
    // Longer than a quick run of selections, so the two rows are two steps.
    await wait(1000);
    readableRow().click();
    await wait(800);
    let backNext = true;
    const travel = () => {
      document.querySelector(backNext ? '.toolbar [aria-label=\"Back\"]' : '.toolbar [aria-label=\"Forward\"]').click();
      backNext = !backNext;
    };
    await toggleTwice('back and forward', travel, [...frame, 'history', 'project', 'profile']);
    // The donut's legend highlights a category in the list: only colors change.
    await toggleTwice('category highlight', click('.cost-legend__row'), [...frame, 'legend', 'firstLegend', 'firstRow']);
    // Sessions → Preview: switching a layer off and on again keeps the switches and the head in place.
    [...document.querySelectorAll('.sidebar-row')].find((row) => row.textContent.includes('Sessions')).click();
    await wait(800);
    document.querySelector('.session-list [aria-label="Preview"]').click();
    await wait(800);
    await toggleTwice('preview layer', click('.layer-chip'), [...frame, 'layers', 'firstLayer', 'detailHead']);
    // A past session and back to Preview: the session list stays where it is.
    let pastNext = true;
    const pickSession = () => {
      const options = document.querySelectorAll('.session-list [role="option"]');
      if (options.length < 2) throw new Error('no past session in the list');
      options[pastNext ? 1 : 0].click();
      pastNext = !pastNext;
    };
    await toggleTwice('past session', pickSession, [...frame, 'sessionList']);
    report(drift.length === 0 ? 'OK' : 'DRIFT ' + drift.join(' | '));
  } catch (error) {
    report('ERROR ' + error);
  }
})()"

# WebKit suspends timers in a window behind others; each call wakes the page.
for _ in {1..240}; do
  sleep 0.5
  "$ROOT/scripts/dev/js.sh" "0" >/dev/null 2>&1 || true
  line=$(grep -a -o "$MARK [^\"]*" "$LOG" | head -1) && [[ -n "$line" ]] && break
done
result=${line#"$MARK "}
case "$result" in
  OK) echo "No drift"; exit 0 ;;
  "") echo "No result in $LOG"; exit 1 ;;
  *) echo "${result//' | '/$'\n'}"; exit 1 ;;
esac

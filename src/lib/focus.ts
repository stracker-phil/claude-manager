const ITEMS_LIST = '[role="listbox"][aria-label="Items"]';

/** Where the keys go when nothing holds them: the item list, so ↑↓ keep working. */
export function focusList(): void {
  document.querySelector<HTMLElement>(ITEMS_LIST)?.focus();
}

/** After a field or panel closes: the list takes the keys unless something else already has them. */
export function restoreFocus(): void {
  requestAnimationFrame(() => {
    const active = document.activeElement;
    if (!active || active === document.body) focusList();
  });
}

/** Panes Focus Previous / Next Pane cycle through; any pane not on screen is skipped. */
const PANES: { pane: string; targets: string[] }[] = [
  { pane: 'aside[aria-label="Sidebar"]', targets: ['.sidebar-row[aria-current="true"]', ".sidebar-row"] },
  { pane: 'section[aria-label="Items"]', targets: [ITEMS_LIST] },
  { pane: 'section[aria-label="Detail"]', targets: [".detail-pane__body"] },
];

/** Moves the focus to the pane `step` places after the one that has it (−1: before), wrapping around. */
export function focusPane(step: 1 | -1): void {
  const panes = PANES.flatMap(({ pane, targets }) => {
    const element = document.querySelector<HTMLElement>(pane);
    const focusable = targets.map((target) => element?.querySelector<HTMLElement>(target)).find(Boolean);
    return element && focusable ? [{ element, focusable }] : [];
  });
  if (panes.length === 0) return;
  const at = panes.findIndex(({ element }) => element.contains(document.activeElement));
  if (at < 0) {
    panes[step > 0 ? 0 : panes.length - 1].focusable.focus();
    return;
  }
  panes[(at + step + panes.length) % panes.length].focusable.focus();
}

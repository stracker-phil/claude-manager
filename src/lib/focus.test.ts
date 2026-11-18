import { afterEach, describe, expect, it } from "vitest";
import { focusPane } from "./focus";

const sidebar = '<aside aria-label="Sidebar"><button class="sidebar-row" aria-label="Sidebar row"></button></aside>';
const items = '<section aria-label="Items"><div role="listbox" aria-label="Items" tabindex="0"></div></section>';
const detail = '<section aria-label="Detail"><div class="detail-pane__body" aria-label="Detail body" tabindex="-1"></div></section>';

const show = (html: string) => {
  document.body.innerHTML = html;
};
const focused = () => document.activeElement?.getAttribute("aria-label");

afterEach(() => {
  document.body.innerHTML = "";
});

describe("focusPane", () => {
  it("moves from the sidebar to the list to the detail and wraps back to the sidebar", () => {
    show(sidebar + items + detail);
    document.querySelector<HTMLElement>(".sidebar-row")!.focus();

    focusPane(1);
    expect(focused()).toBe("Items");
    focusPane(1);
    expect(focused()).toBe("Detail body");
    focusPane(1);
    expect(focused()).toBe("Sidebar row");
  });

  it("moves backwards and wraps from the sidebar to the detail", () => {
    show(sidebar + items + detail);
    document.querySelector<HTMLElement>(".sidebar-row")!.focus();

    focusPane(-1);
    expect(focused()).toBe("Detail body");
    focusPane(-1);
    expect(focused()).toBe("Items");
  });

  it("skips a hidden sidebar", () => {
    show(items + detail);
    document.querySelector<HTMLElement>('[role="listbox"]')!.focus();

    focusPane(-1);

    expect(focused()).toBe("Detail body");
  });

  it("prefers the current sidebar row as the sidebar's focus target", () => {
    show(
      '<aside aria-label="Sidebar"><button class="sidebar-row" aria-label="First"></button>' +
        '<button class="sidebar-row" aria-current="true" aria-label="Current"></button></aside>' +
        items,
    );
    document.querySelector<HTMLElement>('[role="listbox"]')!.focus();

    focusPane(1);

    expect(focused()).toBe("Current");
  });

  it.each([
    [1, "Sidebar row"],
    [-1, "Detail body"],
  ] as const)("starts at the %i end when no pane has the focus", (step, expected) => {
    show(sidebar + items + detail);

    focusPane(step);

    expect(focused()).toBe(expected);
  });

  it("does nothing when no pane is on screen", () => {
    show("<p>Empty</p>");

    focusPane(1);

    expect(document.activeElement).toBe(document.body);
  });
});

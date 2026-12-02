import { shownToasts } from "@burrow/ui";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Block, type Inline } from "../api";
import { resetStore } from "../state/store";
import { heading, outlinedBody, paragraph, text } from "../test/itemDetail";
import { MarkdownView } from "./MarkdownView";
import { resetDetail } from "./state";

const mocked = vi.mocked(api, true);

const ROW = "skill:release-notes";
const renderBody = (blocks: Block[]) => render(<MarkdownView row={ROW} blocks={blocks} />);
const inline = (...content: Inline[]) => renderBody([{ kind: "paragraph", content }]);
const link = (href: string, external: boolean): Inline => ({ kind: "link", href, external, content: [text("the guide")] });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.openUrl.mockResolvedValue(undefined);
  resetStore();
  resetDetail();
});

describe("MarkdownView", () => {
  describe("blocks", () => {
    it("renders a heading one level below the item's title", () => {
      renderBody([heading(1, "usage", "Usage"), heading(3, "notes", "Notes")]);

      expect(screen.getByRole("heading", { name: /Usage$/, level: 3 })).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: /Notes$/, level: 5 })).toBeInTheDocument();
    });

    it("renders an unordered list with its items", () => {
      renderBody([{ kind: "list", ordered: false, start: null, items: [{ checked: null, blocks: [paragraph("One")] }, { checked: null, blocks: [paragraph("Two")] }] }]);

      expect(within(screen.getByRole("list")).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["One", "Two"]);
    });

    it("starts an ordered list at its own number", () => {
      renderBody([{ kind: "list", ordered: true, start: 3, items: [{ checked: null, blocks: [paragraph("Third")] }] }]);

      expect(screen.getByRole("list")).toHaveAttribute("start", "3");
    });

    it("shows a task item's box as done or open", () => {
      renderBody([
        {
          kind: "list",
          ordered: false,
          start: null,
          items: [
            { checked: true, blocks: [paragraph("Ship")] },
            { checked: false, blocks: [paragraph("Announce")] },
          ],
        },
      ]);

      expect(screen.getByLabelText("Done")).toBeInTheDocument();
      expect(screen.getByLabelText("Open")).toBeInTheDocument();
    });

    it("renders nested lists inside their item", () => {
      const inner: Block = { kind: "list", ordered: false, start: null, items: [{ checked: null, blocks: [paragraph("Inner")] }] };
      renderBody([{ kind: "list", ordered: false, start: null, items: [{ checked: null, blocks: [paragraph("Outer"), inner] }] }]);

      const [outer] = screen.getAllByRole("listitem");
      expect(within(outer).getByRole("listitem")).toHaveTextContent("Inner");
    });

    it("renders a code block with its language", () => {
      renderBody([{ kind: "code", language: "sh", text: "bun run build" }]);

      const code = screen.getByText("bun run build");
      expect(code.closest("pre")).toHaveAttribute("data-language", "sh");
    });

    it("renders a quote around its blocks", () => {
      renderBody([{ kind: "quote", blocks: [paragraph("Measure twice.")] }]);

      expect(screen.getByText("Measure twice.").closest("blockquote")).toBeInTheDocument();
    });

    it("renders a table with its head, rows and column alignment", () => {
      renderBody([
        {
          kind: "table",
          align: ["left", "right"],
          head: [[text("Tool")], [text("Cost")]],
          rows: [[[text("Read")], [text("12")]]],
        },
      ]);

      expect(screen.getByRole("columnheader", { name: "Tool" })).toHaveStyle({ textAlign: "left" });
      expect(screen.getByRole("columnheader", { name: "Cost" })).toHaveStyle({ textAlign: "right" });
      expect(screen.getByRole("cell", { name: "12" })).toHaveStyle({ textAlign: "right" });
    });

    it("renders a rule", () => {
      renderBody([{ kind: "rule" }]);

      expect(screen.getByRole("separator")).toBeInTheDocument();
    });

    it("shows an HTML block as its text", () => {
      renderBody([{ kind: "html", text: "<details>Open me</details>" }]);

      expect(screen.getByText("<details>Open me</details>")).toBeInTheDocument();
    });
  });

  describe("inline text", () => {
    it("renders emphasis, strong text, strike-through and inline code", () => {
      inline(
        { kind: "emphasis", content: [text("soft")] },
        { kind: "strong", content: [text("loud")] },
        { kind: "strike", content: [text("old")] },
        { kind: "code", text: "git tag" },
      );

      expect(screen.getByText("soft").tagName).toBe("EM");
      expect(screen.getByText("loud").tagName).toBe("STRONG");
      expect(screen.getByText("old").tagName).toBe("S");
      expect(screen.getByText("git tag").tagName).toBe("CODE");
    });

    it("renders a hard line break", () => {
      const { container } = inline(text("first"), { kind: "break" }, text("second"));

      expect(container.querySelector("br")).toBeInTheDocument();
    });

    it("shows an image as its alt text and path without loading it", () => {
      const { container } = inline({ kind: "image", alt: "Architecture diagram", src: "https://example.com/diagram.png" });

      expect(screen.getByText("Architecture diagram")).toBeInTheDocument();
      expect(screen.getByText("https://example.com/diagram.png")).toBeInTheDocument();
      expect(container.querySelector("img")).not.toBeInTheDocument();
    });

    it("names an image without alt text Image", () => {
      inline({ kind: "image", alt: "", src: "diagram.png" });

      expect(screen.getByText("Image")).toBeInTheDocument();
    });
  });

  describe("links", () => {
    it("opens an external link in the browser instead of navigating", async () => {
      inline(link("https://example.com/guide", true));

      await userEvent.click(screen.getByRole("link", { name: "the guide" }));

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.com/guide");
    });

    it("shows a local link as text that opens nothing", async () => {
      inline(link("docs/guide.md", false));

      await userEvent.click(screen.getByText("the guide"));

      expect(screen.queryByRole("link")).not.toBeInTheDocument();
      expect(screen.getByText("the guide")).toHaveAttribute("title", "docs/guide.md");
      expect(mocked.openUrl).not.toHaveBeenCalled();
    });

    it("shows an error toast when the browser can't open the link", async () => {
      mocked.openUrl.mockRejectedValue({ kind: "invalid", message: "Only https links open", field: null });
      inline(link("https://example.com/guide", true));

      await userEvent.click(screen.getByRole("link", { name: "the guide" }));

      await vi.waitFor(() => expect(shownToasts().map((t) => t.message)).toEqual(["Could not open the link: Only https links open"]));
    });
  });

  describe("folding", () => {
    // A heading's name starts with its chevron's label.
    const titled = (title: string) => new RegExp(`${title}$`);
    const fold = (title: string) => screen.getByRole("heading", { name: titled(title) }).querySelector("button")!;

    it("hides what is below a heading up to the next heading of the same level when its chevron is clicked", async () => {
      renderBody(outlinedBody().body);

      await userEvent.click(fold("Overview"));

      expect(screen.queryByText("Opening text.")).not.toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: titled("Details") })).not.toBeInTheDocument();
      expect(screen.queryByText("Detail text.")).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: titled("Usage") })).toBeInTheDocument();
      expect(screen.getByText("Usage text.")).toBeInTheDocument();
    });

    it("hides only up to the next heading of a higher level when a sub-heading is folded", async () => {
      renderBody(outlinedBody().body);

      await userEvent.click(fold("Details"));

      expect(screen.queryByText("Detail text.")).not.toBeInTheDocument();
      expect(screen.getByText("Opening text.")).toBeInTheDocument();
      expect(screen.getByText("Usage text.")).toBeInTheDocument();
    });

    it("shows what was hidden when the chevron is clicked again", async () => {
      renderBody(outlinedBody().body);
      await userEvent.click(fold("Overview"));

      await userEvent.click(fold("Overview"));

      expect(screen.getByText("Opening text.")).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: titled("Details") })).toBeInTheDocument();
    });

    it("tells the chevron's state by its label and aria-expanded", async () => {
      renderBody(outlinedBody().body);
      expect(fold("Overview")).toHaveAccessibleName("Fold");
      expect(fold("Overview")).toHaveAttribute("aria-expanded", "true");

      await userEvent.click(fold("Overview"));

      expect(fold("Overview")).toHaveAccessibleName("Unfold");
      expect(fold("Overview")).toHaveAttribute("aria-expanded", "false");
    });

    it("keeps the fold of one item apart from another's", async () => {
      const { rerender } = renderBody(outlinedBody().body);
      await userEvent.click(fold("Overview"));

      rerender(<MarkdownView row="skill:other" blocks={outlinedBody().body} />);

      expect(screen.getByText("Opening text.")).toBeInTheDocument();
    });
  });
});

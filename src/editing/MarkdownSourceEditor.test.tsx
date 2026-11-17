import { act, render, screen, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { setText, typeAtEnd, viewOf } from "../test/codeMirror";
import { MarkdownSourceEditor } from "./MarkdownSourceEditor";

const textbox = () => screen.findByRole("textbox", { name: "Body" });

const spans = (container: HTMLElement, name: string) => [...container.querySelectorAll(`.syntax-${name}`)].map((span) => span.textContent);

function renderEditor(props: Partial<ComponentProps<typeof MarkdownSourceEditor>> = {}) {
  const onChange = vi.fn();
  const view = render(<MarkdownSourceEditor value="" onChange={onChange} label="Body" language="markdown" {...props} />);
  return { ...view, onChange };
}

describe("MarkdownSourceEditor", () => {
  describe("the text box", () => {
    it("is an editable text box named by its label and showing the value", async () => {
      renderEditor({ value: "Hello there" });

      const box = await textbox();

      expect(box).toHaveAttribute("contenteditable", "true");
      expect(box).toHaveTextContent("Hello there");
    });

    it("reports the new text when the document changes", async () => {
      const { onChange } = renderEditor({ value: "Hello" });

      typeAtEnd(await textbox(), " world");

      expect(onChange).toHaveBeenLastCalledWith("Hello world");
    });

    it("replaces its text with a new value without reporting it back", async () => {
      const { rerender, onChange } = renderEditor({ value: "Before" });
      await textbox();

      rerender(<MarkdownSourceEditor value="After" onChange={onChange} label="Body" language="markdown" />);

      expect(await textbox()).toHaveTextContent("After");
      expect(await textbox()).not.toHaveTextContent("Before");
      expect(onChange).not.toHaveBeenCalled();
    });

    it("keeps reporting edits made after a value was replaced", async () => {
      const { rerender, onChange } = renderEditor({ value: "Before" });
      rerender(<MarkdownSourceEditor value="After" onChange={onChange} label="Body" language="markdown" />);

      setText(await textbox(), "Edited");

      expect(onChange).toHaveBeenLastCalledWith("Edited");
    });

    it("marks the text box invalid only while invalid is set", async () => {
      const { rerender, onChange } = renderEditor({ invalid: true });
      expect(await textbox()).toHaveAttribute("aria-invalid", "true");

      rerender(<MarkdownSourceEditor value="" onChange={onChange} label="Body" language="markdown" invalid={false} />);

      expect(await textbox()).not.toHaveAttribute("aria-invalid");
    });
  });

  describe("Markdown syntax", () => {
    it("marks a heading", async () => {
      const { container } = renderEditor({ value: "# Release Notes\n\nPlain text" });
      await textbox();

      expect(spans(container, "heading").join("")).toContain("Release Notes");
      expect(spans(container, "heading").join("")).not.toContain("Plain text");
    });

    it("marks a --- block on the first line as frontmatter", async () => {
      const { container } = renderEditor({ value: "---\nname: demo\n---\nBody text" });
      await textbox();

      const meta = spans(container, "meta").join("\n");

      expect(meta).toContain("name: demo");
      expect(meta).not.toContain("Body text");
    });

    it("does not read a --- block further down as frontmatter", async () => {
      const { container } = renderEditor({ value: "Intro\n\n---\nname: demo\n---\n" });
      await textbox();

      expect(spans(container, "meta").join("\n")).not.toContain("name: demo");
    });

    it("adds no syntax marks for plain text", async () => {
      const { container } = renderEditor({ value: "# Not a heading\n---\nname: demo\n---", language: "plain" });
      await textbox();

      expect(container.querySelectorAll("[class*='syntax-']")).toHaveLength(0);
    });
  });

  describe("issue marks", () => {
    const underlined = (container: HTMLElement, severity: string) =>
      [...container.querySelectorAll(`.cm-issue.cm-issue--${severity}`)].map((span) => span.textContent).join("|");

    it("underlines each mark in its severity", async () => {
      const { container } = renderEditor({
        value: "Read ../guide.md and then Grepp it",
        marks: [
          { from: 5, to: 16, severity: "warning" },
          { from: 26, to: 31, severity: "hint" },
        ],
      });
      await textbox();

      expect(underlined(container, "warning")).toBe("../guide.md");
      expect(underlined(container, "hint")).toBe("Grepp");
    });

    it("replaces the underlines when the marks change and removes them when none are left", async () => {
      const { container, rerender, onChange } = renderEditor({ value: "Read ../guide.md now", marks: [{ from: 5, to: 16, severity: "warning" }] });
      await textbox();
      const props = { value: "Read ../guide.md now", onChange, label: "Body", language: "markdown" } as const;

      rerender(<MarkdownSourceEditor {...props} marks={[{ from: 17, to: 20, severity: "error" }]} />);
      await vi.waitFor(() => expect(underlined(container, "error")).toBe("now"));
      expect(underlined(container, "warning")).toBe("");

      rerender(<MarkdownSourceEditor {...props} marks={[]} />);
      await vi.waitFor(() => expect(container.querySelectorAll(".cm-issue")).toHaveLength(0));
    });

    it("keeps an underline on its text when text is added before it", async () => {
      const { container } = renderEditor({ value: "Read ../guide.md", marks: [{ from: 5, to: 16, severity: "warning" }] });
      const box = await textbox();

      act(() => {
        viewOf(box).dispatch({ changes: { from: 0, insert: "So " }, userEvent: "input.type" });
      });

      expect(underlined(container, "warning")).toBe("../guide.md");
    });

    it("draws nothing for a range past the end of the text or an empty one", async () => {
      const { container } = renderEditor({
        value: "Short",
        marks: [
          { from: 40, to: 50, severity: "warning" },
          { from: 2, to: 2, severity: "hint" },
        ],
      });
      await textbox();

      expect(container.querySelectorAll(".cm-issue")).toHaveLength(0);
    });
  });

  describe("revealing a range", () => {
    const selection = (box: HTMLElement) => viewOf(box).state.selection.main;

    it("selects the range and focuses the editor when asked to", async () => {
      const { rerender, onChange } = renderEditor({ value: "Read ../guide.md now" });
      const box = await textbox();

      rerender(<MarkdownSourceEditor value="Read ../guide.md now" onChange={onChange} label="Body" language="markdown" reveal={{ from: 5, to: 16, count: 1 }} />);

      await vi.waitFor(() => expect(selection(box)).toMatchObject({ from: 5, to: 16 }));
      expect(box).toHaveFocus();
    });

    it("selects the range it was opened with once it has loaded", async () => {
      renderEditor({ value: "Read ../guide.md now", reveal: { from: 5, to: 16, count: 1 } });

      const box = await textbox();

      expect(selection(box)).toMatchObject({ from: 5, to: 16 });
    });

    it("selects the range again for a repeated request", async () => {
      const { rerender, onChange } = renderEditor({ value: "Read ../guide.md now", reveal: { from: 5, to: 16, count: 1 } });
      const box = await textbox();
      act(() => viewOf(box).dispatch({ selection: { anchor: 0 } }));

      rerender(<MarkdownSourceEditor value="Read ../guide.md now" onChange={onChange} label="Body" language="markdown" reveal={{ from: 5, to: 16, count: 2 }} />);

      await vi.waitFor(() => expect(selection(box)).toMatchObject({ from: 5, to: 16 }));
    });

    it("keeps a range past the end of the text inside it", async () => {
      renderEditor({ value: "Short", reveal: { from: 3, to: 99, count: 1 } });

      const box = await textbox();

      expect(selection(box)).toMatchObject({ from: 3, to: 5 });
    });
  });

  describe("find", () => {
    it("opens the find panel with Mod-F", async () => {
      const { container } = renderEditor({ value: "Find me" });
      await userEvent.click(await textbox());

      await userEvent.keyboard("{Meta>}f{/Meta}");

      const panel = container.querySelector<HTMLElement>(".cm-search");
      expect(panel).not.toBeNull();
      expect(within(panel!).getByRole("textbox", { name: "Find" })).toBeInTheDocument();
    });
  });
});

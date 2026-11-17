import { render, screen, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { setText, typeAtEnd } from "../test/codeMirror";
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

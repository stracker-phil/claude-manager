import { FormField } from "@burrow/ui";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { TokenField } from "./TokenField";

function Harness({ initial = [], commaSeparated }: { initial?: string[]; commaSeparated: boolean }) {
  const [items, setItems] = useState(initial);
  return <TokenField items={items} onChange={setItems} label="Tools" commaSeparated={commaSeparated} />;
}

const field = () => screen.getByRole("textbox", { name: "Tools" });
const tokens = () => screen.getAllByRole("button").map((button) => button.getAttribute("aria-label"));

describe("TokenField", () => {
  it("adds what was typed as a token on Enter", async () => {
    render(<Harness commaSeparated={false} />);

    await userEvent.type(field(), "Read{Enter}");

    expect(tokens()).toEqual(["Remove Read"]);
    expect(field()).toHaveValue("");
  });

  it("leaves Enter to an input method that is still composing", async () => {
    render(<Harness commaSeparated={false} />);
    await userEvent.type(field(), "Read");

    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });

    expect(screen.queryAllByRole("button")).toEqual([]);
    expect(field()).toHaveValue("Read");
  });

  it("adds what was typed when the field loses focus", async () => {
    render(<Harness commaSeparated={false} />);

    await userEvent.type(field(), "Read");
    await userEvent.tab();

    expect(tokens()).toEqual(["Remove Read"]);
  });

  it("adds nothing for blank text", async () => {
    render(<Harness commaSeparated={false} />);

    await userEvent.type(field(), "   {Enter}");

    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("adds a token on a comma in a comma-separated field", async () => {
    render(<Harness commaSeparated />);

    await userEvent.type(field(), "Read,Grep,");

    expect(tokens()).toEqual(["Remove Read", "Remove Grep"]);
  });

  it("splits pasted comma-separated text into tokens", async () => {
    render(<Harness commaSeparated />);

    await userEvent.click(field());
    await userEvent.paste("Read, Grep ,Edit");
    await userEvent.keyboard("{Enter}");

    expect(tokens()).toEqual(["Remove Read", "Remove Grep", "Remove Edit"]);
  });

  it("keeps a comma inside the entry of a list field", async () => {
    render(<Harness commaSeparated={false} />);

    await userEvent.type(field(), "src/a,b/**{Enter}");

    expect(tokens()).toEqual(["Remove src/a,b/**"]);
  });

  it("removes a token with its × button", async () => {
    render(<Harness initial={["Read", "Grep"]} commaSeparated />);

    await userEvent.click(screen.getByRole("button", { name: "Remove Read" }));

    expect(tokens()).toEqual(["Remove Grep"]);
  });

  it("removes the last token on Backspace in the empty field", async () => {
    render(<Harness initial={["Read", "Grep"]} commaSeparated />);

    await userEvent.click(field());
    await userEvent.keyboard("{Backspace}");

    expect(tokens()).toEqual(["Remove Read"]);
  });

  describe("in a form field", () => {
    const renderInField = (error?: string) =>
      render(
        <FormField label="Tools" error={error}>
          {(control) => <TokenField control={control} items={[]} onChange={() => {}} label="Tools" commaSeparated />}
        </FormField>,
      );

    it("is focused by a click on the field's label", async () => {
      renderInField();

      await userEvent.click(screen.getByText("Tools", { selector: "label" }));

      expect(field()).toHaveFocus();
    });

    it("is invalid and described by the field's error", () => {
      renderInField("Unknown tool");

      expect(field()).toBeInvalid();
      expect(field()).toHaveAccessibleDescription("Unknown tool");
    });

    it("is valid and undescribed without an error", () => {
      renderInField();

      expect(field()).toBeValid();
      expect(field()).not.toHaveAccessibleDescription();
    });
  });

  it("keeps the tokens on Backspace while there is text to delete", async () => {
    render(<Harness initial={["Read"]} commaSeparated />);

    await userEvent.type(field(), "Gr{Backspace}");

    expect(tokens()).toEqual(["Remove Read"]);
    expect(field()).toHaveValue("G");
  });
});

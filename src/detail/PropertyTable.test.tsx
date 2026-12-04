import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Property } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { glossaryEntry } from "../test/goTo";
import { PropertyTable } from "./PropertyTable";

const mocked = vi.mocked(api, true);

const property = (patch: Partial<Property> & Pick<Property, "key" | "label" | "value">): Property => patch;

function renderTable(rows: Property[]) {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <PropertyTable rows={rows} label="Properties" />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe("PropertyTable", () => {
  describe("row headers", () => {
    it("shows a frontmatter field's key as written and keeps its label in the tooltip", async () => {
      mocked.glossary.mockResolvedValue([glossaryEntry("property:disable-model-invocation", "Keeps Claude from using it on its own.")]);
      renderTable([
        property({ key: "disable-model-invocation", label: "Disable Model Invocation", showsKey: true, value: { kind: "text", text: "true" } }),
      ]);

      const header = screen.getByRole("rowheader", { name: "disable-model-invocation" });

      await vi.waitFor(() => expect(header.title).toBe("Disable Model Invocation\nKeeps Claude from using it on its own."));
    });

    it("shows the label of a row that doesn't show its key", () => {
      renderTable([property({ key: "command", label: "Command", value: { kind: "code", text: "bun run build" } })]);

      expect(screen.getByRole("rowheader", { name: "Command" })).toBeInTheDocument();
      expect(screen.queryByRole("rowheader", { name: "command" })).not.toBeInTheDocument();
    });
  });

  it("tags each row with its field so Next Issue can find it", () => {
    renderTable([
      property({ key: "allowed-tools", label: "Allowed Tools", showsKey: true, value: { kind: "text", text: "Read" } }),
      property({ key: "model", label: "Model", value: { kind: "text", text: "opus" } }),
    ]);

    expect(screen.getByRole("row", { name: /allowed-tools/ })).toHaveAttribute("data-issue-field", "allowed-tools");
    expect(screen.getByRole("row", { name: /Model/ })).toHaveAttribute("data-issue-field", "model");
  });

  describe("descriptions", () => {
    it("shows a row's description below its value", () => {
      renderTable([
        property({ key: "model", label: "Model", value: { kind: "text", text: "opus" }, description: "The model sessions start with." }),
      ]);

      const row = screen.getByRole("row", { name: /Model/ });

      expect(within(row).getByText("opus")).toBeInTheDocument();
      expect(within(row).getByText("The model sessions start with.")).toBeInTheDocument();
    });

    it("shows no description line for a row without one", () => {
      renderTable([property({ key: "model", label: "Model", value: { kind: "text", text: "opus" } })]);

      expect(screen.getByRole("row", { name: "Model opus" })).toBeInTheDocument();
    });
  });

  describe("values", () => {
    it.each([
      [true, true],
      [false, false],
    ])("shows a flag that is %s as a switch that can't be toggled while reading", (on, checked) => {
      renderTable([property({ key: "user-invocable", label: "User Invocable", showsKey: true, value: { kind: "flag", on } })]);

      const flag = screen.getByRole("switch", { name: "User Invocable" });

      if (checked) expect(flag).toBeChecked();
      else expect(flag).not.toBeChecked();
      expect(flag).toBeDisabled();
      expect(flag).toHaveAttribute("aria-readonly", "true");
    });

    it("shows a swatch value with its color and name", () => {
      renderTable([property({ key: "color", label: "Color", value: { kind: "swatch", name: "blue", swatch: "blue" } })]);

      const row = screen.getByRole("row", { name: /blue/ });

      expect(within(row).getByText("blue")).toBeInTheDocument();
      expect(row.querySelector(".swatch--blue")).not.toBeNull();
    });

    it("shows the name of a swatch with an unknown color without a color dot", () => {
      renderTable([property({ key: "color", label: "Color", value: { kind: "swatch", name: "chartreuse", swatch: null } })]);

      const row = screen.getByRole("row", { name: /chartreuse/ });

      expect(row.querySelector(".swatch")).toBeNull();
    });

    it("sets a derived value apart from one the file states", () => {
      renderTable([
        property({ key: "model", label: "Model", derived: true, value: { kind: "text", text: "Inherits" } }),
        property({ key: "tools", label: "Tools", value: { kind: "text", text: "Read" } }),
      ]);

      expect(screen.getByText("Inherits").closest("td")).toHaveClass("properties__value--derived");
      expect(screen.getByText("Read").closest("td")).not.toHaveClass("properties__value--derived");
    });
  });
});

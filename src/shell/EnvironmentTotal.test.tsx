import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { environment } from "../test/environment";
import { EnvironmentTotal } from "./EnvironmentTotal";

const mocked = vi.mocked(api, true);

function renderTotal() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <EnvironmentTotal />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.getEnvironment.mockResolvedValue(environment());
});

describe("EnvironmentTotal", () => {
  it("shows the every-session estimate once the environment is read", async () => {
    renderTotal();

    expect(await screen.findByText("≈ 18.4k tokens")).toBeInTheDocument();
  });

  it("renders nothing before the environment is read", () => {
    mocked.getEnvironment.mockReturnValue(new Promise(() => {}));

    const { container } = renderTotal();

    expect(container).toBeEmptyDOMElement();
  });

  it("explains the window shares and the model in its tooltip", async () => {
    renderTotal();

    const total = await screen.findByText("≈ 18.4k tokens");

    expect(total).toHaveAttribute("title", expect.stringContaining("9% of a 200k window, 2% of a 1M window"));
    expect(total).toHaveAttribute("title", expect.stringContaining("Model: opus"));
  });

  it("leaves the model out of the tooltip when Claude Code's default applies", async () => {
    mocked.getEnvironment.mockResolvedValue(environment({ model: null }));

    renderTotal();

    const total = await screen.findByText("≈ 18.4k tokens");
    expect(total.getAttribute("title")).not.toContain("Model:");
  });
});

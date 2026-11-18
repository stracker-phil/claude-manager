import { beforeEach, describe, expect, it } from "vitest";
import { resetPreview, usePreview } from "./state";

beforeEach(() => resetPreview());

describe("toggleFolded", () => {
  it("folds a block and unfolds it on the second call", () => {
    usePreview.getState().toggleFolded("memory");
    expect(usePreview.getState().folded).toEqual(["memory"]);

    usePreview.getState().toggleFolded("memory");
    expect(usePreview.getState().folded).toEqual([]);
  });

  it("folds blocks independently", () => {
    usePreview.getState().toggleFolded("memory");
    usePreview.getState().toggleFolded("skills");
    usePreview.getState().toggleFolded("memory");

    expect(usePreview.getState().folded).toEqual(["skills"]);
  });
});

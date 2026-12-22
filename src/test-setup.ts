import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { installDomStubs, resetWindowState } from "@burrow/ui/testing";
import { afterEach } from "vitest";

installDomStubs();

// jsdom has no layout; CodeMirror measures its text in an animation frame, which may run after the test ended.
Range.prototype.getClientRects ??= () => [] as unknown as DOMRectList;

afterEach(cleanup);
afterEach(resetWindowState);

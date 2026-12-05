import { describe, expect, it } from "vitest";
import { canvasBeside, flowChatHref, setCanvasBeside } from "./flowBeside";

describe("flowBeside", () => {
  // FR-wf-22
  it("remembers the workflow open beside the chat", () => {
    expect(canvasBeside()).toBeNull();
    setCanvasBeside(3);
    expect(canvasBeside()).toBe(3);
    setCanvasBeside(null);
    expect(canvasBeside()).toBeNull();
  });

  it("builds the address of the canvas with a chat beside it", () => {
    expect(flowChatHref(3, 2, 9)).toBe("#/automation/3/chat/2/9");
  });
});

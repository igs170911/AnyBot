import { renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { emit } from "../features/shell/events.testutil";
import {
  canvasBeside,
  flowChatHref,
  jumpedFor,
  setCanvasBeside,
  useFollowFlows,
} from "./flowBeside";

vi.mock(
  "./eventStream",
  async () =>
    (await import("../features/shell/events.testutil")).eventStreamMock,
);

afterEach(() => {
  window.location.hash = "";
});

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

  // FR-wf-22: the Bot of this conversation changes a workflow: it opens beside the chat
  it("follows a workflow the Bot of this conversation changes", () => {
    const { unmount } = renderHook(() => useFollowFlows(2, 9, true));
    emit("flow.changed", { thread_id: 8, body: { flow_id: 3, touched: [2] } });
    emit("flow.changed", { thread_id: 9, body: { flow_id: 3 } });
    expect(window.location.hash).toBe("");
    emit("flow.changed", { thread_id: 9, body: { flow_id: 3, touched: [2] } });
    expect(window.location.hash).toBe("#/automation/3/chat/2/9");
    // the canvas that opens next still lights what that change touched
    expect(jumpedFor(3, 2000)).toEqual([2]);
    expect(jumpedFor(4, 2000)).toEqual([]);
    unmount();
  });

  it("does not follow on a phone", () => {
    renderHook(() => useFollowFlows(2, 9, false));
    emit("flow.changed", { thread_id: 9, body: { flow_id: 3, touched: [2] } });
    expect(window.location.hash).toBe("");
  });
});

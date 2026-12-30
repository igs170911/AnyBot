import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { currentToasts, resetToasts } from "../ui/toastStore";
import { useLiveView } from "./useLiveView";

class FakeSocket {
  static all: FakeSocket[] = [];
  static OPEN = 1;
  binaryType = "";
  readyState = 1;
  onmessage: ((e: { data: string | ArrayBuffer }) => void) | null = null;
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  sent: string[] = [];
  constructor(public url: string) {
    FakeSocket.all.push(this);
  }
  send(text: string) {
    this.sent.push(text);
  }
  close() {
    this.readyState = 3;
  }
}

const jpeg = () => {
  const bytes = new Uint8Array([0, 10, 0, 20, 0, 10, 0, 20, 0xff, 0xd8, 1]);
  return bytes.buffer;
};

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  FakeSocket.all = [];
});

describe("useLiveView", () => {
  it("tracks_connection_state_revokes_frame_on_clearFrame_and_notifies_dropped_input", () => {
    vi.stubGlobal("WebSocket", FakeSocket);
    let seq = 0;
    URL.createObjectURL = vi.fn(() => `blob:frame-${++seq}`);
    const revoke = vi.fn();
    URL.revokeObjectURL = revoke;

    const { result, rerender } = renderHook(() =>
      useLiveView<{ ok: boolean }>("/api/machines/1/screen/live"),
    );
    const firstClear = result.current.clearFrame;
    const ws = FakeSocket.all[0] as FakeSocket;

    act(() => {
      ws.onmessage?.({ data: '{"ok":true}' });
      ws.onmessage?.({ data: jpeg() });
    });
    expect(result.current.connected).toBe(true);
    expect(result.current.frame?.url).toBe("blob:frame-1");

    rerender();
    expect(result.current.clearFrame).toBe(firstClear);

    act(() => result.current.clearFrame());
    expect(result.current.frame).toBeNull();
    expect(revoke).toHaveBeenCalledWith("blob:frame-1");

    act(() => {
      ws.readyState = 3;
      ws.onclose?.();
    });
    expect(result.current.connected).toBe(false);

    act(() => result.current.send({ type: "text", text: "hi" }));
    expect(currentToasts()).toHaveLength(1);
  });
});

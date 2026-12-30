import { afterEach, describe, expect, it, vi } from "vitest";
import { openLiveSocket, readFrame } from "./liveSocket";

class FakeSocket {
  static all: FakeSocket[] = [];
  binaryType = "";
  readyState = 1;
  sent: string[] = [];
  closed = false;
  onmessage: ((e: { data: string | ArrayBuffer }) => void) | null = null;
  onclose: (() => void) | null = null;
  static OPEN = 1;
  constructor(public url: string) {
    FakeSocket.all.push(this);
  }
  send(text: string) {
    this.sent.push(text);
  }
  close() {
    this.closed = true;
  }
}

/** A picture message: the four sizes, then the bytes of the JPEG. */
const message = (w: number, h: number, sw: number, sh: number) => {
  const bytes = new Uint8Array([0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xd8, 9]);
  const head = new DataView(bytes.buffer);
  [w, h, sw, sh].forEach((n, i) => {
    head.setUint16(i * 2, n);
  });
  return bytes.buffer;
};

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
  FakeSocket.all = [];
});

const stub = () => {
  vi.stubGlobal("WebSocket", FakeSocket);
  URL.createObjectURL = vi.fn(() => "blob:x");
};

describe("the live socket", () => {
  // FR-scr-14
  it("reads_a_picture_message_into_an_object_url_and_its_sizes", () => {
    stub();
    const f = readFrame(message(1280, 720, 2560, 1440));
    expect(f).toEqual({ url: "blob:x", w: 1280, h: 720, sw: 2560, sh: 1440 });
    expect(readFrame(new ArrayBuffer(8))).toBeNull();
  });

  // FR-scr-14
  it("passes_state_and_pictures_up_and_sends_input_down_the_same_line", () => {
    stub();
    const state = vi.fn();
    const frame = vi.fn();
    const live = openLiveSocket("/api/machines/2/screen/live", {
      state,
      frame,
    });
    const ws = FakeSocket.all[0] as FakeSocket;
    expect(ws.binaryType).toBe("arraybuffer");
    expect(ws.url).toContain("/api/machines/2/screen/live");
    ws.onmessage?.({ data: '{"id":2,"screen":true}' });
    ws.onmessage?.({ data: "not json" });
    ws.onmessage?.({ data: message(10, 20, 30, 40) });
    expect(state).toHaveBeenCalledTimes(1);
    expect(state).toHaveBeenCalledWith({ id: 2, screen: true });
    expect(frame).toHaveBeenCalledWith(
      expect.objectContaining({ w: 10, h: 20 }),
    );
    live.send({ type: "text", text: "hi" });
    expect(JSON.parse(ws.sent[0] ?? "")).toEqual({ type: "text", text: "hi" });
    live.close();
    expect(ws.closed).toBe(true);
  });

  // FR-br-14
  it("tells_an_input_that_did_not_go_through_apart_from_the_state", () => {
    stub();
    const state = vi.fn();
    const failed = vi.fn();
    openLiveSocket("/x", { state, frame: vi.fn(), failed });
    const ws = FakeSocket.all[0] as FakeSocket;
    ws.onmessage?.({
      data: '{"notice":"input_failed","code":"input_timeout"}',
    });
    expect(failed).toHaveBeenCalledWith("input_timeout");
    expect(state).not.toHaveBeenCalled();
  });

  it("opens_again_when_the_line_drops_but_not_after_it_was_closed", () => {
    stub();
    vi.useFakeTimers();
    const closed = vi.fn();
    const live = openLiveSocket("/x", {
      state: vi.fn(),
      frame: vi.fn(),
      closed,
    });
    FakeSocket.all[0]?.onclose?.();
    expect(closed).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1100);
    expect(FakeSocket.all).toHaveLength(2);
    live.close();
    FakeSocket.all[1]?.onclose?.();
    expect(closed).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(5000);
    expect(FakeSocket.all).toHaveLength(2);
  });

  it("reports_failed_when_sending_while_disconnected_instead_of_dropping_silently", () => {
    stub();
    const failed = vi.fn();
    const live = openLiveSocket("/x", {
      state: vi.fn(),
      frame: vi.fn(),
      failed,
    });
    const ws = FakeSocket.all[0] as FakeSocket;
    ws.readyState = 3;
    live.send({ type: "text", text: "hi" });
    expect(ws.sent).toEqual([]);
    expect(failed).toHaveBeenCalledWith("live_disconnected");
  });
});

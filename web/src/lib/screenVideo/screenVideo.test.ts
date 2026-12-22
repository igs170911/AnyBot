import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeRtc } from "./fakeRtc.testutil";
import { forgetBlocked, openScreenVideo } from "./screenVideo";

const post = vi.fn();
vi.mock("../request", () => ({ request: (...a: unknown[]) => post(...a) }));

class FakeSocket {
  static made: FakeSocket[] = [];
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((e: { data: ArrayBuffer }) => void) | null = null;
  binaryType = "";
  sent: unknown[] = [];
  closed = false;
  constructor(readonly url: string) {
    FakeSocket.made.push(this);
  }
  send(d: unknown) {
    this.sent.push(d);
  }
  close() {
    this.closed = true;
  }
}

class FakeSource extends EventTarget {
  static made: FakeSource[] = [];
  readyState = "closed";
  types: string[] = [];
  pieces: Uint8Array[] = [];
  constructor() {
    super();
    FakeSource.made.push(this);
  }
  addSourceBuffer(type: string) {
    this.types.push(type);
    const pieces = this.pieces;
    return Object.assign(new EventTarget(), {
      updating: false,
      appendBuffer: (d: Uint8Array) => pieces.push(d),
    });
  }
}

const KEY = [
  1, 0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x28, 0xda, 1, 0, 0, 0, 1, 0x68, 0xce, 0, 0,
  0, 1, 0x65, 9,
];

function watch(el = document.createElement("video")) {
  const told: string[] = [];
  const hold = document.createElement("canvas");
  const drawn = vi.fn();
  hold.getContext = (() => ({ drawImage: drawn })) as never;
  el.play = vi.fn(async () => undefined);
  el.load = vi.fn();
  const stop = openScreenVideo(
    el,
    hold,
    { machine: 3 },
    {
      size: (s) => told.push(`${s.w}x${s.h}`),
      live: (on) => told.push(on ? "live" : "stale"),
      error: (e) => {
        if (e) told.push(e);
      },
    },
  );
  const shows = (w: number, h: number) => {
    Object.defineProperty(el, "videoWidth", { value: w, configurable: true });
    Object.defineProperty(el, "videoHeight", { value: h, configurable: true });
    el.dispatchEvent(new Event("resize"));
  };
  return { el, hold, drawn, told, stop, shows };
}

const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);

beforeEach(() => {
  vi.useFakeTimers();
  forgetBlocked();
  FakeRtc.made.length = 0;
  FakeSocket.made.length = 0;
  FakeSource.made.length = 0;
  post.mockReset();
  post.mockResolvedValue({ sdp: "answer" });
  vi.stubGlobal("RTCPeerConnection", FakeRtc);
  vi.stubGlobal("WebSocket", FakeSocket);
  vi.stubGlobal("MediaSource", FakeSource);
  URL.createObjectURL = () => "blob:x";
  URL.revokeObjectURL = () => undefined;
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("openScreenVideo", () => {
  // INV-live-5
  it("comes_over_the_pages_own_port_when_webrtc_does_not_get_through_and_remembers_it", async () => {
    const first = watch();
    await wait(1400);
    expect(FakeSocket.made.length).toBe(0);
    await wait(200);
    expect(FakeRtc.made[0].closed).toBe(true);
    const ws = FakeSocket.made[0];
    expect(ws.url).toMatch(
      /^ws:.*\/api\/machines\/3\/screen\/video\?again=true$/,
    );
    ws.onopen?.();
    const source = FakeSource.made[0];
    // a picture that comes before the player is open is not lost, and each is told to have come
    ws.onmessage?.({ data: new Uint8Array(KEY).buffer });
    expect(source.types).toEqual([]);
    source.readyState = "open";
    ws.onmessage?.({ data: new Uint8Array([0, 0, 0, 1, 0x61, 5]).buffer });
    expect(source.types).toEqual(['video/mp4; codecs="avc1.42c028"']);
    expect(ws.sent.length).toBe(2);
    first.shows(1600, 900);
    expect(first.told).toEqual(["1600x900", "live"]);
    first.stop();
    expect(ws.closed).toBe(true);
    // the next look does not wait for WebRTC again
    const next = watch();
    await wait(0);
    expect(FakeRtc.made.length).toBe(1);
    expect(FakeSocket.made[1].url).toMatch(/screen\/video$/);
    next.stop();
  });

  // INV-live-5
  it("stays_with_webrtc_when_it_gets_through", async () => {
    const v = watch();
    await wait(300);
    FakeRtc.made[0].connectionState = "connected";
    FakeRtc.made[0].onconnectionstatechange?.();
    v.shows(1280, 720);
    for (let i = 1; i < 10; i++) {
      FakeRtc.made[0].frames = i;
      await wait(1000);
    }
    expect([FakeRtc.made.length, FakeSocket.made.length]).toEqual([1, 0]);
    expect(v.told).toEqual(["1280x720", "live"]);
    v.stop();
  });

  // INV-live-6
  it("a_picture_that_stopped_coming_is_not_called_live_and_the_line_is_made_again", async () => {
    const v = watch();
    await wait(300);
    FakeRtc.made[0].connectionState = "connected";
    FakeRtc.made[0].onconnectionstatechange?.();
    v.shows(1280, 720);
    // still connected, but nothing new comes
    await wait(5000);
    expect(v.told).toEqual(["1280x720", "live", "stale"]);
    expect(v.drawn).toHaveBeenCalledWith(v.el, 0, 0);
    expect([v.hold.width, v.hold.height]).toEqual([1280, 720]);
    expect(FakeRtc.made.length).toBe(2);
    expect(post.mock.calls.at(-1)?.[1]).toBe(
      "/machines/3/screen/stream?again=true",
    );
    // the 2×2 black picture Chrome shows for a line that ended is no picture
    v.shows(2, 2);
    expect(v.told.at(-1)).toBe("stale");
    v.shows(1280, 720);
    expect(v.told.at(-1)).toBe("live");
    v.stop();
  });

  it("the_other_way_is_tried_when_the_socket_does_not_open_so_the_server_can_say_why", async () => {
    post.mockResolvedValue({ sdp: "answer" });
    const v = watch();
    await wait(1600);
    post.mockRejectedValue(new Error("no encoder"));
    FakeSocket.made[0].onclose?.();
    await wait(1100);
    expect(v.told).toEqual(["no encoder"]);
    v.stop();
    const made = FakeRtc.made.length + FakeSocket.made.length;
    await wait(20_000);
    expect(FakeRtc.made.length + FakeSocket.made.length).toBe(made);
  });
});

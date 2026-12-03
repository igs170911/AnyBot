import { afterEach, describe, expect, it, vi } from "vitest";
import { browserLiveApi, watchBrowser } from "./browserLive";
import { fakeApi } from "./fakeApi.testutil";

afterEach(() => vi.unstubAllGlobals());

class FakeSource {
  static last: FakeSource;
  closed = false;
  handlers = new Map<string, (e: Event) => void>();
  constructor(public url: string) {
    FakeSource.last = this;
  }
  addEventListener(name: string, h: (e: Event) => void) {
    this.handlers.set(name, h);
  }
  close() {
    this.closed = true;
  }
  emit(name: string, data: string) {
    this.handlers.get(name)?.(new MessageEvent(name, { data }));
  }
}

describe("watchBrowser", () => {
  it("passes_state_and_frames_on_ignores_bad_json_and_closes", () => {
    vi.stubGlobal("EventSource", FakeSource);
    const state = vi.fn();
    const frame = vi.fn();
    const close = watchBrowser(7, { state, frame });
    const es = FakeSource.last;
    expect(es.url).toBe("/api/threads/7/browser/live");
    es.emit("state", '{"live":true}');
    es.emit("frame", '{"data":"x","w":1,"h":2}');
    es.emit("state", "not json");
    es.emit("frame", "not json");
    expect(state).toHaveBeenCalledTimes(1);
    expect(state).toHaveBeenCalledWith({ live: true });
    expect(frame).toHaveBeenCalledWith({ data: "x", w: 1, h: 2 });
    close();
    expect(es.closed).toBe(true);
  });
});

describe("browserLiveApi", () => {
  it("reads_the_status_takes_over_and_sends_input", async () => {
    const api = fakeApi({
      "GET /threads/:id/browser": { live: true, taken: false },
      "PUT /threads/:id/browser/taken": { taken: true },
      "POST /threads/:id/browser/input": { ok: true },
    });
    expect(await browserLiveApi.status(4)).toEqual({
      live: true,
      taken: false,
    });
    await browserLiveApi.take(4, true);
    await browserLiveApi.send(4, { type: "key", key: "a" });
    expect(api.called("PUT /threads/:id/browser/taken")[0]?.body).toEqual({
      taken: true,
    });
    expect(api.called("POST /threads/:id/browser/input")[0]?.body).toEqual({
      type: "key",
      key: "a",
    });
  });
});

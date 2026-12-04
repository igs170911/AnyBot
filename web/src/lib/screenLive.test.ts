import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import { screenLiveApi, watchScreen } from "./screenLive";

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

describe("the screen live view", () => {
  // FR-scr-14
  it("watches_a_machine_passes_state_and_frames_on_and_closes", () => {
    vi.stubGlobal("EventSource", FakeSource);
    const state = vi.fn();
    const frame = vi.fn();
    const close = watchScreen(2, { state, frame });
    expect(FakeSource.last.url).toBe("/api/machines/2/screen/live");
    FakeSource.last.emit("state", '{"id":2,"screen":true}');
    FakeSource.last.emit("frame", '{"data":"x","mime":"image/png"}');
    FakeSource.last.emit("frame", "not json");
    expect(state).toHaveBeenCalledWith({ id: 2, screen: true });
    expect(frame).toHaveBeenCalledTimes(1);
    close();
    expect(FakeSource.last.closed).toBe(true);
  });

  // FR-scr-15
  it("takes_gives_back_and_sends_input_by_machine", async () => {
    const api = fakeApi({
      "PUT /machines/:id/screen/taken": { taken: true },
      "POST /machines/:id/screen/input": { ok: true },
      "GET /threads/:id/screen": { machine: null },
    });
    await screenLiveApi.take(2, true);
    expect(api.called("PUT /machines/:id/screen/taken")[0]?.body).toEqual({
      taken: true,
    });
    await screenLiveApi.send(2, { type: "key", key: "a" });
    expect(api.called("POST /machines/:id/screen/input")[0]?.path).toBe(
      "/machines/2/screen/input",
    );
    expect(await screenLiveApi.ofThread(9)).toEqual({ machine: null });
  });
});

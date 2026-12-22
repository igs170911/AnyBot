import { describe, expect, it } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import {
  screenLiveApi,
  screenLivePath,
  screenViewer,
  videoViewer,
} from "./screenLive";

describe("the screen live view", () => {
  // FR-scr-14
  it("has_one_socket_per_machine", () => {
    expect(screenLivePath(2)).toBe("/api/machines/2/screen/live");
  });

  it("asks_for_the_screen_as_a_conversation_sees_it", () => {
    // a Bot working on a desktop of its own is shown there
    expect(screenLivePath(2, 7)).toBe("/api/machines/2/screen/live?thread=7");
    expect(screenViewer()).toBe("");
    expect(videoViewer()).toBe("");
    expect(videoViewer(4, true)).toBe("?thread=4&again=true");
  });

  // FR-scr-15
  it("takes_and_gives_back_by_machine", async () => {
    const api = fakeApi({ "PUT /machines/:id/screen/taken": { taken: true } });
    await screenLiveApi.take(2, true);
    await screenLiveApi.take(2, false);
    const calls = api.called("PUT /machines/:id/screen/taken");
    expect(calls[0]?.path).toBe("/machines/2/screen/taken");
    expect(calls.map((c) => c.body)).toEqual([
      { taken: true },
      { taken: false },
    ]);
  });
});

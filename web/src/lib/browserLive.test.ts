import { describe, expect, it } from "vitest";
import { browserLiveApi, browserLivePath } from "./browserLive";
import { fakeApi } from "./fakeApi.testutil";

describe("the browser live view", () => {
  // FR-br-13
  it("has_one_socket_per_thread", () => {
    expect(browserLivePath(7)).toBe("/api/threads/7/browser/live");
  });

  // FR-br-14
  it("takes_over_and_gives_back", async () => {
    const api = fakeApi({ "PUT /threads/:id/browser/taken": { taken: true } });
    await browserLiveApi.take(4, true);
    await browserLiveApi.take(4, false);
    const calls = api.called("PUT /threads/:id/browser/taken");
    expect(calls.map((c) => c.body)).toEqual([
      { taken: true },
      { taken: false },
    ]);
  });
});

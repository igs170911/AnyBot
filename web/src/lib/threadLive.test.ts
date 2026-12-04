import { describe, expect, it } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import { threadLiveApi } from "./threadLive";

describe("threadLiveApi", () => {
  // FR-scr-16
  it("asks_which_picture_a_conversation_has", async () => {
    const live = { current: "none", browser: null, screen: null };
    fakeApi({ "GET /threads/:id/live": live });
    expect(await threadLiveApi.get(9)).toEqual(live);
  });
});

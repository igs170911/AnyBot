import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import { thread } from "./fixtures.testutil";
import { newThread } from "./newThread";

afterEach(() => vi.unstubAllGlobals());

describe("newThread", () => {
  it("makes a conversation and opens it", async () => {
    const api = fakeApi({ "POST /bots/:id/threads": thread(42, 3) });
    await newThread(3);
    expect(api.called("POST /bots/:id/threads")[0].path).toBe(
      "/bots/3/threads",
    );
    expect(window.location.hash).toBe("#/chat/3/42");
  });

  it("started in a project it stays there", async () => {
    const api = fakeApi({
      "GET /threads/:id": thread(5, 3, { project: "/code/app" }),
      "POST /bots/:id/threads": thread(43, 3),
    });
    await newThread(3, 5);
    expect(api.called("POST /bots/:id/threads")[0].body).toEqual({
      project: "/code/app",
    });
  });
});

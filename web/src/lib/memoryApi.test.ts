import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "./fakeApi.testutil";
import { memoryApi, NO_MEMORY_FILTER } from "./memoryApi";

afterEach(() => vi.unstubAllGlobals());

describe("memoryApi", () => {
  it("asks_for_one_bots_notes_with_the_filters_that_are_set", async () => {
    const api = fakeApi({ "GET /memory": { stats: {}, notes: [] } });
    await memoryApi.list({ side: "own", bot: 3 });
    await memoryApi.list(
      { side: "shared" },
      { kind: "person", by: "bot", show: "pinned", q: " 王 " },
    );
    await memoryApi.list(
      { side: "shared" },
      { ...NO_MEMORY_FILTER, show: "deleted" },
    );
    const urls = api.called("GET /memory").map((c) => c.url.search);
    expect(urls[0]).toBe("?scope=bot&bot=3");
    expect(urls[1]).toContain("scope=all");
    expect(urls[1]).toContain("kind=person");
    expect(urls[1]).toContain("by=bot");
    expect(urls[1]).toContain("pinned=true");
    expect(urls[1]).toContain("q=%E7%8E%8B");
    expect(urls[2]).toContain("deleted=true");
  });

  it("each_call_uses_its_own_route_and_body", async () => {
    const api = fakeApi({
      "GET /memory/:id": {},
      "POST /memory": {},
      "PUT /memory/:id": {},
      "POST /memory/:id/delete": { ok: true },
      "POST /memory/:id/restore": { ok: true },
      "GET /memory/suggestions": { similar: [], idle: [] },
      "POST /memory/keep": { ok: true },
      "POST /memory/merge": {},
    });
    await memoryApi.note(1);
    await memoryApi.create("t", "b", 2);
    await memoryApi.update(1, { pinned: true });
    await memoryApi.remove(1);
    await memoryApi.restore(1);
    await memoryApi.suggestions({ side: "shared" });
    await memoryApi.keepBoth(1, 2);
    await memoryApi.merge(1, 2);
    expect(api.called("POST /memory")[0]?.body).toEqual({
      title: "t",
      body: "b",
      bot: 2,
    });
    expect(api.called("PUT /memory/:id")[0]?.body).toEqual({ pinned: true });
    expect(api.called("POST /memory/keep")[0]?.body).toEqual({ a: 1, b: 2 });
    expect(api.called("POST /memory/merge")[0]?.body).toEqual({
      keep: 1,
      drop: 2,
    });
    expect(api.calls).toHaveLength(8);
  });
});

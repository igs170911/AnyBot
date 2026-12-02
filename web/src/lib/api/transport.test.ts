import { afterEach, describe, expect, it, vi } from "vitest";
import { setLang } from "../../i18n";
import { api, tryAsk } from "../api";
import { fakeApi, reply } from "../fakeApi.testutil";
import { ApiError, request } from "../request";

afterEach(() => {
  vi.unstubAllGlobals();
  setLang("zh-TW");
});

describe("request_errors", () => {
  it("a_failed_status_becomes_an_ApiError_with_status_and_text", async () => {
    fakeApi({ "GET /bots/:id": () => reply(404, { error: "沒有這隻" }) });
    const err = await api.bot(1).catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err.status).toBe(404);
    expect(err.message).toBe("沒有這隻");
  });
  it("a_network_failure_is_status_0", async () => {
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("down")));
    const err = (await request("GET", "/x").catch((e) => e)) as ApiError;
    expect(err.status).toBe(0);
  });
  it("sends_json_content_type_only_with_a_body", async () => {
    const f = vi.fn(async () => new Response("null"));
    vi.stubGlobal("fetch", f);
    await request("POST", "/a", { x: 1 });
    await request("GET", "/b");
    const calls = f.mock.calls as unknown as [string, RequestInit][];
    expect(calls[0][1].headers).toEqual({ "Content-Type": "application/json" });
    expect(calls[0][1].body).toBe('{"x":1}');
    expect(calls[1][1].headers).toBeUndefined();
    expect(calls[1][1].body).toBeUndefined();
  });
});

describe("uploadAttachment", () => {
  it("posts_the_file_bytes_with_name_and_bot", async () => {
    const f = vi.fn(async () => new Response(JSON.stringify({ id: "a1" })));
    vi.stubGlobal("fetch", f);
    const file = new File(["hi"], "a b.txt");
    expect(await api.uploadAttachment(file, 4)).toEqual({ id: "a1" });
    const [url, init] = f.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe("/api/attachments?name=a%20b.txt&bot=4");
    expect(init.method).toBe("POST");
    expect(init.body).toBe(file);
  });
  it("omits_bot_when_not_given", async () => {
    const f = vi.fn(async () => new Response("{}"));
    vi.stubGlobal("fetch", f);
    await api.uploadAttachment(new File(["x"], "n"));
    expect((f.mock.calls[0] as unknown as [string])[0]).toBe(
      "/api/attachments?name=n",
    );
  });
  it("maps_errors_and_offline", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => reply(413, { error: "太大" })),
    );
    const big = await api
      .uploadAttachment(new File(["x"], "n"))
      .catch((e) => e);
    expect([big.status, big.message]).toEqual([413, "太大"]);
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("x")));
    const off = await api
      .uploadAttachment(new File(["x"], "n"))
      .catch((e) => e);
    expect(off.status).toBe(0);
  });
});

function sseBody(chunks: string[]): Response {
  const enc = new TextEncoder();
  const stream = new ReadableStream({
    start(c) {
      for (const s of chunks) c.enqueue(enc.encode(s));
      c.close();
    },
  });
  return new Response(stream);
}

describe("tryAsk", () => {
  it("delivers_each_event_even_when_split_across_chunks", async () => {
    const e1 = { type: "text_delta", text: "he" };
    const e2 = { type: "done", reason: "stop" };
    const line1 = `data: ${JSON.stringify(e1)}\n\n`;
    const line2 = `data: ${JSON.stringify(e2)}\n\n`;
    const f = vi.fn(async () =>
      sseBody([line1.slice(0, 10), line1.slice(10) + line2]),
    );
    vi.stubGlobal("fetch", f);
    const got: unknown[] = [];
    await tryAsk(3, "m", "hi", (e) => got.push(e));
    expect(got).toEqual([e1, e2]);
    const [url, init] = f.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe("/api/providers/3/try");
    expect(JSON.parse(init.body as string)).toEqual({ model: "m", text: "hi" });
  });
  it("throws_ApiError_on_a_bad_status", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => reply(502, { error: "壞了" })),
    );
    const err = await tryAsk(3, "m", "hi", () => {}).catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect([err.status, err.message]).toEqual([502, "壞了"]);
  });
});

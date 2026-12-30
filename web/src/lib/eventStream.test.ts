import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "./api";
import { fakeApi, reply } from "./fakeApi.testutil";

class FakeES {
  static all: FakeES[] = [];
  static CLOSED = 2;
  readyState = 1;
  onopen: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onmessage: ((m: MessageEvent) => void) | null = null;
  closed = false;
  constructor(public url: string) {
    FakeES.all.push(this);
  }
  close() {
    this.closed = true;
  }
  send(ev: Partial<ServerEvent>) {
    this.onmessage?.({ data: JSON.stringify(ev) } as MessageEvent);
  }
}

const ev = (seq: number): ServerEvent => ({
  seq,
  at_ms: 0,
  kind: "k",
  actor: "a",
  body: null,
  client_id: null,
  thread_id: null,
  turn_id: null,
  bot_id: null,
});

async function load() {
  vi.resetModules();
  return await import("./eventStream");
}

beforeEach(() => {
  FakeES.all = [];
  vi.stubGlobal("EventSource", FakeES);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("event stream", () => {
  it("starts_from_the_servers_newest_seq_and_resolves_eventsStarted", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 41 } });
    mod.startEvents();
    await mod.eventsStarted();
    expect(FakeES.all.map((s) => s.url)).toEqual(["/api/events?since=41"]);
    mod.stopEvents();
  });

  it("start_twice_opens_one_connection", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 1 } });
    mod.startEvents();
    mod.startEvents();
    await mod.eventsStarted();
    expect(FakeES.all).toHaveLength(1);
    mod.stopEvents();
  });

  it("subscribers_get_each_event_in_order_and_latest_dedupes_by_seq", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 0 } });
    const seen: number[] = [];
    mod.onServerEvent((e) => seen.push(e.seq));
    const { result } = renderHook(() => mod.useEvents());
    mod.startEvents();
    await mod.eventsStarted();
    const es = FakeES.all[0];
    expect(result.current.link).toBe("connecting");
    act(() => es.onopen?.());
    expect(result.current.link).toBe("online");
    act(() => {
      es.send(ev(1));
      es.send(ev(2));
      es.send(ev(2));
    });
    expect(seen).toEqual([1, 2, 2]);
    expect(result.current.latest.map((e) => e.seq)).toEqual([2, 1]);
    mod.stopEvents();
  });

  it("keeps_only_the_ten_newest_and_unsubscribe_stops_delivery", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 0 } });
    const seen: number[] = [];
    const off = mod.onServerEvent((e) => seen.push(e.seq));
    const { result } = renderHook(() => mod.useEvents());
    mod.startEvents();
    await mod.eventsStarted();
    act(() => {
      for (let i = 1; i <= 12; i++) FakeES.all[0].send(ev(i));
    });
    expect(result.current.latest).toHaveLength(10);
    expect(result.current.latest[0].seq).toBe(12);
    off();
    act(() => FakeES.all[0].send(ev(13)));
    expect(seen).toHaveLength(12);
    mod.stopEvents();
  });

  it("reconnects_from_the_last_seq_after_the_browser_gives_up", async () => {
    vi.useFakeTimers();
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 5 } });
    const { result } = renderHook(() => mod.useEvents());
    mod.startEvents();
    await vi.advanceTimersByTimeAsync(0);
    const first = FakeES.all[0];
    act(() => first.send(ev(9)));
    first.readyState = FakeES.CLOSED;
    act(() => first.onerror?.());
    expect(result.current.link).toBe("reconnecting");
    expect(first.closed).toBe(true);
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(FakeES.all.map((s) => s.url)).toEqual([
      "/api/events?since=5",
      "/api/events?since=9",
    ]);
    mod.stopEvents();
  });

  it("an_error_while_the_browser_retries_keeps_the_connection", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 0 } });
    mod.startEvents();
    await mod.eventsStarted();
    const es = FakeES.all[0];
    es.readyState = 0;
    es.onerror?.();
    expect(es.closed).toBe(false);
    expect(FakeES.all).toHaveLength(1);
    mod.stopEvents();
  });

  it("retries_the_tail_request_until_it_works", async () => {
    vi.useFakeTimers();
    const mod = await load();
    let n = 0;
    fakeApi({
      "GET /events/tail": () => (++n < 2 ? reply(500, {}) : { seq: 7 }),
    });
    mod.startEvents();
    await vi.advanceTimersByTimeAsync(0);
    expect(FakeES.all).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(2000);
    expect(FakeES.all.map((s) => s.url)).toEqual(["/api/events?since=7"]);
    mod.stopEvents();
  });

  it("stopEvents_closes_the_source_and_resets_state", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 3 } });
    mod.startEvents();
    await mod.eventsStarted();
    act(() => {
      FakeES.all[0].onopen?.();
      FakeES.all[0].send(ev(4));
    });
    act(() => mod.stopEvents());
    expect(FakeES.all[0].closed).toBe(true);
    expect(renderHook(() => mod.useEvents()).result.current).toEqual({
      link: "connecting",
      latest: [],
    });
    mod.startEvents();
    await mod.eventsStarted();
    expect(FakeES.all[1].url).toBe("/api/events?since=3");
    mod.stopEvents();
  });

  it("freshId_is_24_hex_chars_and_differs", async () => {
    const mod = await load();
    const a = mod.freshId();
    expect(a).toMatch(/^[0-9a-f]{24}$/);
    expect(mod.freshId()).not.toBe(a);
  });

  it("ignores_malformed_sse_payloads_and_keeps_delivering_later_events", async () => {
    const mod = await load();
    fakeApi({ "GET /events/tail": { seq: 0 } });
    const seen: number[] = [];
    mod.onServerEvent((e) => seen.push(e.seq));
    mod.startEvents();
    await mod.eventsStarted();
    const es = FakeES.all[0];
    expect(() =>
      es.onmessage?.({ data: "not json" } as MessageEvent),
    ).not.toThrow();
    act(() => es.send(ev(5)));
    expect(seen).toEqual([5]);
    mod.stopEvents();
  });
});

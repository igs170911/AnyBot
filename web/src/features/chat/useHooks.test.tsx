import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mkBot, push } from "../../lib/chatKit.testutil";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { useErrorEnv } from "./useErrorEnv";
import { useMembers } from "./useMembers";
import { useProviderNames } from "./useProviderNames";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("../../lib/chatKit.testutil")).streamMock(await orig()),
);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const prov = (id: number, name: string) => ({ id, name });

describe("useMembers", () => {
  it("returns_group_members_in_speaking_order", async () => {
    fakeApi({
      "GET /bots": {
        bots: [mkBot({ id: 1, name: "A" }), mkBot({ id: 2, name: "B" })],
      },
    });
    const group = mkBot({ id: 9, kind: "group", members: [2, 1, 99] });
    const { result } = renderHook(() => useMembers(group));
    await waitFor(() => expect(result.current.members).toHaveLength(2));
    expect(result.current.members.map((b) => b.name)).toEqual(["B", "A"]);
    expect(result.current.everyone).toHaveLength(2);
  });

  it("a_plain_bot_loads_nothing", () => {
    const api = fakeApi({ "GET /bots": { bots: [] } });
    const { result } = renderHook(() => useMembers(mkBot()));
    expect(result.current.members).toEqual([]);
    expect(api.calls).toHaveLength(0);
  });

  it("reloads_when_a_bot_event_arrives", async () => {
    const api = fakeApi({ "GET /bots": { bots: [mkBot({ name: "A" })] } });
    const group = mkBot({ id: 9, kind: "group", members: [1] });
    const { result } = renderHook(() => useMembers(group));
    await waitFor(() => expect(result.current.members[0]?.name).toBe("A"));
    api.on("GET /bots", { bots: [mkBot({ name: "Renamed" })] });
    act(() => push("bot.updated", {}));
    await waitFor(() => expect(result.current.members[0].name).toBe("Renamed"));
    act(() => push("chat.user", {}));
    expect(api.called("GET /bots")).toHaveLength(2);
  });
});

describe("useProviderNames", () => {
  it("maps_ids_to_service_names", async () => {
    fakeApi({ "GET /providers": { providers: [prov(3, "Claude")] } });
    const { result } = renderHook(() => useProviderNames());
    await waitFor(() => expect(result.current(3)).toBe("Claude"));
    expect(result.current(null)).toBe("");
    expect(result.current(4)).toBe("");
  });
});

describe("useErrorEnv", () => {
  const detail = (
    main: number,
    fb: { provider_id: number; model: string }[],
  ) => ({
    ...mkBot(),
    threads: 0,
    models: {
      main: { provider_id: main, model: "m", thinking: "" },
      fallbacks: fb.map((f) => ({ ...f, thinking: "" })),
    },
  });

  it("finds_services_and_names_the_fallback_service", async () => {
    fakeApi({
      "GET /providers": { providers: [prov(1, "Main"), prov(2, "Backup")] },
      "GET /bots/:id": detail(1, [{ provider_id: 2, model: "small" }]),
    });
    const { result } = renderHook(() => useErrorEnv(mkBot()));
    await waitFor(() => expect(result.current.fallback).toBe("Backup"));
    expect(result.current.botId).toBe(1);
    expect(result.current.provider(null)?.name).toBe("Main");
    expect(result.current.provider(2)?.name).toBe("Backup");
  });

  it("same_service_fallback_shows_the_model_name", async () => {
    fakeApi({
      "GET /providers": { providers: [prov(1, "Main")] },
      "GET /bots/:id": detail(1, [{ provider_id: 1, model: "small" }]),
    });
    const { result } = renderHook(() => useErrorEnv(mkBot()));
    await waitFor(() => expect(result.current.fallback).toBe("small"));
  });

  it("no_fallback_is_null", async () => {
    const api = fakeApi({
      "GET /providers": { providers: [] },
      "GET /bots/:id": detail(1, []),
    });
    const { result } = renderHook(() => useErrorEnv(mkBot()));
    await waitFor(() => expect(api.called("GET /bots/:id")).toHaveLength(1));
    expect(result.current.fallback).toBeNull();
  });

  it("a_group_chat_does_not_look_up_a_bot", async () => {
    const api = fakeApi({ "GET /providers": { providers: [] } });
    renderHook(() => useErrorEnv(mkBot({ kind: "group" })));
    await waitFor(() => expect(api.called("GET /providers")).toHaveLength(1));
    expect(api.called("GET /bots/:id")).toHaveLength(0);
  });

  it("reloads_providers_when_the_plan_changes", async () => {
    const api = fakeApi({
      "GET /providers": { providers: [prov(1, "Main")] },
      "GET /bots/:id": detail(1, []),
    });
    renderHook(() => useErrorEnv(mkBot()));
    await waitFor(() => expect(api.called("GET /providers")).toHaveLength(1));
    act(() => push("provider.plan", {}));
    await waitFor(() => expect(api.called("GET /providers")).toHaveLength(2));
  });
});

import { cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { nowOf, nowWaiting } from "../../lib/now.testutil";
import { useLanding } from "./useLanding";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

beforeEach(() => {
  window.location.hash = "#/";
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function land(want = true, atHome = true) {
  const landed = vi.fn();
  const view = renderHook((p) => useLanding({ ...p, landed }), {
    initialProps: { want, atHome },
  });
  return { landed, view };
}
const WAITS = nowOf({ waiting: [nowWaiting(1)] });

describe("where AnyBot opens", () => {
  it("on 「現在」 when something waits", async () => {
    fakeApi({ "GET /now": WAITS });
    const { landed } = land();
    await waitFor(() => expect(landed).toHaveBeenCalled());
    expect(window.location.hash).toBe("#/now");
  });

  it("where it always did when nothing waits, or it cannot tell", async () => {
    for (const answer of [nowOf(), () => reply(500)]) {
      fakeApi({ "GET /now": answer });
      const { landed, view } = land();
      await waitFor(() => expect(landed).toHaveBeenCalled());
      expect(window.location.hash).toBe("#/");
      view.unmount();
    }
  });

  it("never takes the person away from where they went, or back a second time", async () => {
    const api = fakeApi({ "GET /now": WAITS });
    const gone = land(true, false);
    expect(gone.landed).toHaveBeenCalled();
    const later = land(false, true);
    await waitFor(() => expect(api.called("GET /now")).toHaveLength(1));
    await new Promise((r) => setTimeout(r, 20));
    expect(later.landed).not.toHaveBeenCalled();
    expect(window.location.hash).toBe("#/");
  });
});

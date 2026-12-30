import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { nowOf, nowThread } from "../../lib/now.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { putBack } from "./moves";

afterEach(() => {
  resetToasts();
  vi.unstubAllGlobals();
});

describe("now moves", () => {
  it("restores_the_previous_draft_when_stopThread_fails_during_putBack", async () => {
    const api = fakeApi({
      "GET /now": nowOf(),
      "GET /threads/:id/draft": { text: "" },
      "PUT /threads/:id/draft": { ok: true },
      "POST /threads/:id/stop": () => reply(500, { error: "boom" }),
    });
    await putBack(nowThread(5, { status: "running" }));
    const saved = api.called("PUT /threads/:id/draft").map((c) => c.body);
    expect(saved).toEqual([{ text: t("now.carryOn") }, { text: "" }]);
    expect(currentToasts()).toHaveLength(1);
    expect(api.called("GET /now")).toHaveLength(1);
  });
});

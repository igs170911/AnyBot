import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** An external agent that acts without asking is stopped, and the chat says what, why and what to do. */

const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);

test("an agent stopped for acting unasked leaves a notice in the chat that says what it did and what to do", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const p = await context.request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: "claude",
      name: "被停的服務",
      launch: `${FAKE} tool`,
    },
  });
  const pid = ((await p.json()) as { id: number }).id;
  const b = await context.request.post("/api/bots", { data: { name: "乙" } });
  const bot = ((await b.json()) as { id: number }).id;
  try {
    await context.request.put(`/api/bots/${bot}/models`, {
      data: {
        main: { provider_id: pid, model: "default", thinking: "auto" },
        fallbacks: [],
      },
    });
    const r = await context.request.put(
      `/api/settings/bot.permission_mode?bot=${bot}`,
      { data: { value: "ask_all" } },
    );
    expect(r.ok()).toBeTruthy();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("go");
    await page.getByLabel("訊息").press("Enter");
    const notice = page.getByText("沒先問就做了「rm -rf」");
    await expect(notice).toBeVisible();
    await expect(notice).toContainText("到這個 Bot 的「權限」");
    await expect(notice).toContainText("全部放行");
    await page.screenshot({ path: `${SCREENS}/acp-stopped-notice.png` });
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await context.request.delete(`/api/providers/${pid}`);
  }
});

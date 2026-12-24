import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** External agents using AnyBot's tools over MCP, and asking permission. */

/** The pretend agent program; no real agent CLI is ever started. */
const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

/** A Bot whose model is a fake external agent with these words. */
async function agentBot(
  context: BrowserContext,
  name: string,
  words: string,
  settings: Record<string, unknown> = {},
  kind = "claude",
) {
  const p = await context.request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: kind,
      name: `${name}服務`,
      launch: `${FAKE} ${words}`,
    },
  });
  const pid = ((await p.json()) as { id: number }).id;
  const tested = await context.request.post(`/api/providers/${pid}/test`);
  expect(tested.ok()).toBeTruthy();
  const b = await context.request.post("/api/bots", { data: { name } });
  const bot = ((await b.json()) as { id: number }).id;
  const m = await context.request.put(`/api/bots/${bot}/models`, {
    data: {
      main: { provider_id: pid, model: "default", thinking: "auto" },
      fallbacks: [],
    },
  });
  expect(m.ok()).toBeTruthy();
  const all = { "bot.permission_mode": "ask_all", ...settings };
  for (const [key, value] of Object.entries(all)) {
    const r = await context.request.put(`/api/settings/${key}?bot=${bot}`, {
      data: { value },
    });
    expect(r.ok(), `${key}: ${r.status()}`).toBeTruthy();
  }
  return bot;
}

async function openSteps(page: Page) {
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
}

test("an agent calls an AnyBot tool over MCP: card, allow, step with result", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const bot = await agentBot(context, "工具甲", "mcp");
  await page.goto(`/#/chat/${bot}`);
  await say(page, "請用工具 call:now {}");
  await expect(card(page)).toBeVisible();
  await expect(card(page)).toContainText("工具甲");
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${SCREENS}/acp-tool-card.png` });
  await card(page).getByRole("button", { name: "這次允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("UTC");
  await expect(page.locator(".reply .text").last()).toContainText(
    "error=false",
  );
  await expect(card(page)).toHaveCount(0);
  await openSteps(page);
  const line = page.locator(".step-line").first();
  await expect(line).toContainText("看現在的時間");
  await expect(page.locator(".step-decision")).toContainText("這次允許");
  await page.screenshot({ path: `${SCREENS}/acp-steps.png` });
});

test("a refused MCP call comes back to the agent as an error", async ({
  page,
  context,
}) => {
  await login(context);
  const bot = await agentBot(context, "工具乙", "mcp");
  await page.goto(`/#/chat/${bot}`);
  await say(page, "call:now {}");
  await card(page).getByRole("button", { name: "這次拒絕" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("error=true");
});

test("the agent's own permission question shows the same card; reject is answered", async ({
  page,
  context,
}) => {
  await login(context);
  const bot = await agentBot(context, "工具丙", "permopts");
  await page.goto(`/#/chat/${bot}`);
  await say(page, "perm:execute|ls -la");
  await expect(card(page)).toBeVisible();
  await expect(card(page)).toContainText("ls -la");
  await card(page).getByRole("button", { name: "這次拒絕" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("picked=no;");
  await say(page, "perm:execute|ls -la");
  await card(page).getByRole("button", { name: "這次允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText(
    "picked=once;",
  );
});

test("the step limit stops an agent's calls and asks", async ({
  page,
  context,
}) => {
  await login(context);
  const bot = await agentBot(context, "工具丁", "mcp", {
    "bot.permission_mode": "allow_all",
    "bot.max_steps": 3,
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "call:now {}\nrepeat:5");
  await expect(page.getByRole("region", { name: "步數上限" })).toBeVisible();
  await page
    .getByRole("region", { name: "步數上限" })
    .getByRole("button", { name: /停/ })
    .click();
});

// FR-prov-15
test("the models page shows the level of each external agent", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  for (const [name, words] of [
    ["等級 B", "mcp"],
    ["等級 C", "echo"],
  ] as const) {
    const p = await context.request.post("/api/providers", {
      data: {
        mode: "agent",
        agent_kind: "gemini",
        name,
        launch: `${FAKE} ${words}`,
      },
    });
    const id = ((await p.json()) as { id: number }).id;
    expect(
      (await context.request.post(`/api/providers/${id}/test`)).ok(),
    ).toBeTruthy();
  }
  await page.goto("/#/manage/models");
  const b = page.locator(".ui-list-row", { hasText: "等級 B" });
  const c = page.locator(".ui-list-row", { hasText: "等級 C" });
  await expect(b).toContainText("B 級");
  await expect(c).toContainText("C 級");
  await page.screenshot({ path: `${SCREENS}/acp-levels.png` });
});

test("a Codex-like agent that runs a command by itself is not cut off: the command is a step", async ({
  page,
  context,
}) => {
  await login(context);
  const bot = await agentBot(
    context,
    "工具戊",
    "codexlike",
    { "bot.permission_mode": "allow_all" },
    "codex",
  );
  await page.goto(`/#/chat/${bot}`);
  await say(page, "幫我看一下硬碟空間");
  await expect(page.locator(".reply .text").last()).toContainText("disk ok");
  await expect(page.locator(".reply .text").last()).toContainText(
    "mode=workspace-write",
  );
  await openSteps(page);
  await expect(page.locator(".step-line").first()).toContainText("執行指令");
});

import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** Pictures and `/` commands reach an external agent; what could go around AnyBot's permissions does not. */

/** The pretend agent program; no real agent CLI is ever started. It answers with what it was sent. */
const FAKE = `${path.resolve(import.meta.dirname, "../../target/debug/fake_acp_agent")} echo images commands`;

const made: number[] = [];

async function agentBot(context: BrowserContext, name: string) {
  const { request } = context;
  const p = await request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: "claude",
      name: `${name}服務`,
      launch: FAKE,
    },
  });
  const pid = ((await p.json()) as { id: number }).id;
  expect((await request.post(`/api/providers/${pid}/test`)).ok()).toBeTruthy();
  const b = await request.post("/api/bots", { data: { name } });
  const bot = ((await b.json()) as { id: number }).id;
  made.push(bot);
  const main = { provider_id: pid, model: "default", thinking: "auto" };
  const m = await request.put(`/api/bots/${bot}/models`, {
    data: { main, fallbacks: [] },
  });
  expect(m.ok()).toBeTruthy();
  return bot;
}

const box = (page: Page) => page.getByLabel("訊息");
const menu = (page: Page) => page.locator(".slash-list");
const answer = (page: Page) => page.locator(".reply .text").last();

test.afterEach(async ({ context }) => {
  for (const bot of made.splice(0))
    await context.request.delete(`/api/bots/${bot}`);
});

// INV-acp-3
test("the agent's commands are in the 「/」 menu and one picked is sent as a command", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const bot = await agentBot(context, "指令甲");
  await page.goto(`/#/chat/${bot}`);
  await box(page).click();
  await box(page).pressSequentially("/");
  const init = menu(page).getByRole("button", { name: /init/ });
  await expect(init).toContainText("Claude Code");
  await expect(menu(page).getByRole("button", { name: /plugin/ })).toHaveCount(
    0,
  );
  await init.scrollIntoViewIfNeeded();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SCREENS}/agent-commands.png` });
  await box(page).pressSequentially("secur");
  await expect(menu(page).getByRole("button")).toHaveCount(1);
  await expect(menu(page)).toContainText("[path]");
  await box(page).press("Enter");
  await expect(box(page)).toHaveValue("/security-review ");
  await box(page).pressSequentially("src");
  await box(page).press("Enter");
  // nothing but the command: no instructions, no history in front of it
  await expect(answer(page)).toHaveText(/;prompt=\/security-review src$/);

  await box(page).fill("/plugin install x");
  await box(page).press("Enter");
  await expect(page.locator(".reply .text")).toHaveCount(2);
  await expect(answer(page)).toContainText("/plugin install x");
  await expect(answer(page)).not.toHaveText(/prompt=\s*\/plugin/);
});

test("a picture sent on a phone reaches the agent", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await login(context);
  const bot = await agentBot(context, "指令乙");
  await page.goto(`/#/chat/${bot}`);
  const shot = await page.screenshot();
  await page.locator('input[type="file"]').first().setInputFiles({
    name: "壞掉的畫面.png",
    mimeType: "image/png",
    buffer: shot,
  });
  await expect(page.getByText("壞掉的畫面.png").first()).toBeVisible();
  await box(page).fill("這個畫面壞了，幫我修好");
  await box(page).press("Enter");
  await expect(answer(page)).toContainText("image/png");
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SCREENS}/agent-picture-390.png` });
  await box(page).click();
  await box(page).pressSequentially("/");
  const init = menu(page).getByRole("button", { name: /init/ });
  await init.scrollIntoViewIfNeeded();
  await expect(init).toBeInViewport();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SCREENS}/agent-commands-390.png` });
});

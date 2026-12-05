import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { clearFlows, makeFlow } from "./flowsHelpers";
import { login, realBot, SCREENS } from "./helpers";

/** Webhooks, the phone's workflow cards (wiki 18 FR-wf-4, 20; #133). */

const DIR = path.join(SCREENS, "hooks");
const DESK = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

// leave no workflow behind for the specs after this one
test.afterEach(async ({ context }) => clearFlows(context));

test("a webhook called over HTTP runs the workflow with its content, and a phone goes on", async ({
  page,
  context,
  baseURL,
  playwright,
}) => {
  test.setTimeout(240_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = await realBot(context, "收單小幫手");
  const id = await makeFlow(context, "收單", {
    nodes: [
      { id: 1, x: 0, y: 0, type: "trigger", on: "webhook" },
      {
        id: 2,
        x: 330,
        y: 0,
        type: "bot",
        bot,
        task: "只回一句：收到了",
        files: false,
      },
      { id: 3, x: 660, y: 0, type: "approve", prompt: "要回覆客人嗎？" },
    ],
    edges: [
      { from: 1, to: 2 },
      { from: 2, to: 3 },
    ],
  });
  try {
    // FR-wf-4: the trigger's settings show the address and the password
    await page.setViewportSize(DESK);
    await page.goto(`/#/automation/${id}`);
    await page.locator('[data-card="1"]').click();
    const url = page.getByRole("textbox", { name: /呼叫這個網址就執行/ });
    await expect(url).toHaveValue(new RegExp(`/hooks/${id}$`));
    const token = page.getByRole("textbox", { name: "Authorization: Bearer" });
    await expect(token).toHaveValue(/^[0-9a-f]{32}$/);
    await page.screenshot({ path: `${DIR}/hook-settings-1440.png` });
    const secret = await token.inputValue();

    // a caller with no login: real HTTP to the server's port (NFR-wf-4)
    const outside = await playwright.request.newContext({ baseURL });
    const wrong = await outside.post(`/hooks/${id}`, {
      headers: { authorization: "Bearer not-the-password-1234" },
      data: "訂單 42",
    });
    expect(wrong.status()).toBe(401);
    const ok = await outside.post(`/hooks/${id}`, {
      headers: {
        authorization: `Bearer ${secret}`,
        "content-type": "text/plain",
      },
      data: "訂單 42 到了",
    });
    expect(ok.status()).toBe(202);
    await outside.dispose();

    // the run goes through the real model and waits for the person
    await expect(page.getByText("等你確認：要回覆客人嗎？")).toBeVisible({
      timeout: 180_000,
    });
    await page.getByRole("button", { name: "執行紀錄" }).click();
    const log = page.locator(".ui-drawer");
    await expect(log).toContainText("Webhook");
    await page.screenshot({ path: `${DIR}/hook-run-log-1440.png` });
    const runs = await context.request.get(`/api/flows/${id}/runs`);
    const first = (
      (await runs.json()) as {
        runs: { steps: { node: number; output: string }[] }[];
      }
    ).runs[0].steps.find((s) => s.node === 1);
    expect(first?.output).toContain("訂單 42 到了");

    // FR-wf-20: on a phone, the workflow is a card that can go on
    const phone = await context.newPage();
    await phone.setViewportSize(PHONE);
    await phone.goto("/#/automation");
    const card = phone.locator(".ui-section", { hasText: "收單" });
    await expect(card).toContainText("Webhook");
    await expect(card).toContainText("等你確認：要回覆客人嗎？");
    await expect(card).toContainText("第 1 步");
    const wide = await phone.evaluate(
      () => document.documentElement.scrollWidth,
    );
    expect(wide).toBeLessThanOrEqual(390);
    await phone.screenshot({ path: `${DIR}/phone-card-waiting-390.png` });
    await card.getByRole("button", { name: "繼續" }).click();
    await expect(card).not.toContainText("等你確認：");
    await expect(card.getByRole("button", { name: "執行" })).toBeVisible();
    await expect(card.getByText("完成")).toHaveCount(2);
    await phone.screenshot({ path: `${DIR}/phone-card-done-390.png` });
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
  }
});

test("the trigger group of 新增節點 turns the trigger into a webhook", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const id = await makeFlow(context, "空的");
  await page.setViewportSize(DESK);
  await page.goto(`/#/automation/${id}`);
  await page.getByRole("button", { name: "新增節點" }).click();
  const palette = page.getByRole("dialog", { name: "新增節點" });
  await expect(palette.getByRole("button", { name: "手動" })).toBeVisible();
  await page.screenshot({ path: `${DIR}/palette-1440.png` });
  await palette.getByRole("button", { name: "Webhook" }).click();
  await expect(page.locator('[data-card="1"]')).toContainText("Webhook");
  await expect(page.getByRole("button", { name: "換一組" })).toBeVisible();
  const before = await page
    .getByRole("textbox", { name: "Authorization: Bearer" })
    .inputValue();
  await page.getByRole("button", { name: "換一組" }).click();
  await expect(
    page.getByRole("textbox", { name: "Authorization: Bearer" }),
  ).not.toHaveValue(before);
  await page.screenshot({ path: `${DIR}/webhook-trigger-1440.png` });
});

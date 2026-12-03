import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** Gate screens and settings sync (M2.5-7). */

const mode = (bot: number, value: string) => ({
  data: { value },
  url: `/api/settings/bot.permission_mode?bot=${bot}`,
});

// FR-gate-3
test("allow-all shows a red bar on every page; one click goes back to rules", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "放行甲" },
  });
  const bot = ((await r.json()) as { id: number }).id;
  await page.goto("/#/");
  await expect(page.locator(".open-bar")).toHaveCount(0);
  // changed from elsewhere: the open page picks it up without a reload
  const m = mode(bot, "allow_all");
  await context.request.put(m.url, { data: m.data });
  const bar = page.locator(".open-bar").filter({ hasText: "放行甲" });
  await expect(bar).toContainText("正在全部放行");
  await page.screenshot({ path: `${SCREENS}/gate-open-bar-1440.png` });
  await page.goto("/#/manage/system");
  await expect(bar).toBeVisible();
  await bar.getByRole("button", { name: "切回照規則" }).click();
  await expect(page.locator(".open-bar")).toHaveCount(0);
  const now = await context.request.get(
    `/api/settings/bot.permission_mode?bot=${bot}`,
  );
  expect(((await now.json()) as { value: string }).value).toBe("rules");
});

// FR-gate-3
test("the red bar fits a phone", async ({ page, context }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "放行乙" },
  });
  const bot = ((await r.json()) as { id: number }).id;
  const m = mode(bot, "allow_all");
  await context.request.put(m.url, { data: m.data });
  await page.goto("/#/");
  await expect(page.locator(".open-bar")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/gate-open-bar-390.png` });
  await context.request.put(m.url, { data: { value: "rules" } });
});

// FR-chat-9
test("a private key file is refused when it is attached", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "附件關" },
  });
  const bot = ((await r.json()) as { id: number }).id;
  await page.goto(`/#/chat/${bot}`);
  await page.getByTestId("file-input").setInputFiles({
    name: "my.pem",
    mimeType: "text/plain",
    buffer: Buffer.from("secret"),
  });
  await expect(page.locator(".chips .error")).toContainText("*.pem");
  await expect(page.locator(".chips .file-card")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/gate-attachment-blocked.png` });
});

// FR-set-6
test("a setting changed in one tab shows in another without a reload", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "同步甲" },
  });
  const bot = ((await r.json()) as { id: number }).id;
  await page.goto(`/#/manage/bot/${bot}`);
  await page.getByRole("button", { name: /進階/ }).click();
  const steps = page.getByLabel("步數上限", { exact: true });
  const first = await steps.inputValue();
  const next = first === "7" ? "8" : "7";
  // the other tab
  const other = await context.newPage();
  await other.goto(`/#/manage/bot/${bot}`);
  await other.getByRole("button", { name: /進階/ }).click();
  const there = other.getByLabel("步數上限", { exact: true });
  await there.fill(next);
  await there.blur();
  await expect(steps).toHaveValue(next);
  await page.screenshot({ path: `${SCREENS}/settings-sync-1440.png` });
  // the theme follows too
  await page.goto("/#/manage/system");
  await other.goto("/#/manage/system");
  await other.getByRole("radio", { name: "深色" }).check({ force: true });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await other.getByRole("radio", { name: "淺色" }).check({ force: true });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});

// FR-bot-10
test("stop this Bot ends its running turn; delete says how many conversations", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(() => ({ say: "慢慢說", delay: 60000 }));
  try {
    await login(context);
    const bot = await loopBot(context, "停止甲", svc);
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("開始");
    await page.getByLabel("訊息").press("Enter");
    const state = async () =>
      (
        (await (
          await context.request.get(`/api/bots/${bot}/thread`)
        ).json()) as {
          running: boolean;
        }
      ).running;
    await expect.poll(state).toBe(true);
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "停止甲 選項" }).click();
    await page.getByRole("menuitem", { name: "停止這個 Bot" }).click();
    await expect.poll(state).toBe(false);
    await expect(page.getByText("Bot 已停止")).toBeVisible();
    // delete: the confirm says how many conversations go with it
    await page.goto(`/#/manage/bot/${bot}`);
    await page.getByRole("button", { name: "更多" }).first().click();
    await page.getByRole("menuitem", { name: "刪除" }).click();
    await expect(page.getByRole("dialog", { name: "刪除" })).toContainText(
      "1 段對話",
    );
    await page.screenshot({ path: `${SCREENS}/bot-delete-confirm-1440.png` });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "刪除" })
      .click();
    await expect(page).toHaveURL(/#\/manage\/bot$/);
    // the list's 「已刪除 停止甲　復原」 line (the toast says the same)
    const gone = page.locator(".ui-list-row", { hasText: "已刪除 停止甲" });
    await expect(gone).toBeVisible();
    await gone.getByRole("button", { name: "復原" }).click();
    await expect(page.getByRole("link", { name: "停止甲" })).toBeVisible();
  } finally {
    await svc.stop();
  }
});

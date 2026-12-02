import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-history-data");

async function start(
  browser: Browser,
  width: number,
  height: number,
  bot = false,
) {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width, height },
  });
  await login(ctx, { bot });
  return { server, ctx };
}

// FR-bot-23
test("bot_change_history_lists_before_after_and_restores", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser, 1440, 900);
  try {
    const made = await ctx.request.post("/api/bots", {
      data: { name: "小研" },
    });
    const id = ((await made.json()) as { id: number }).id;
    await ctx.request.put(`/api/bots/${id}`, {
      data: { instructions: "第一版指示" },
    });
    await ctx.request.put(`/api/bots/${id}`, {
      data: { instructions: "第二版指示" },
    });
    await ctx.request.put(`/api/settings/bot.max_steps?bot=${id}`, {
      data: { value: 123 },
    });
    const page = await ctx.newPage();
    await page.goto(`/#/manage/bot/${id}`);
    const box = page.getByTestId("change-history");
    await box.getByRole("button", { name: /修改紀錄/ }).click();
    await expect(box.locator("li")).toHaveCount(3);
    await expect(box.locator("li").first()).toContainText("單次最多步數");
    await expect(box.locator("li").first()).toContainText("預設");
    await expect(box.locator("li").first()).toContainText("123");
    await expect(box.locator("li").nth(1)).toContainText("第一版指示");
    await expect(box.locator("li").nth(1)).toContainText("第二版指示");
    await box.locator("li").last().scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/history-bot-1440.png` });
    await box.getByRole("button", { name: "還原 指示" }).first().click();
    await expect(
      page.getByRole("textbox", { name: "指示", exact: true }),
    ).toHaveValue("第一版指示");
    // putting back is logged as a change too
    await expect(box.locator("li")).toHaveCount(4);
    await box.getByRole("button", { name: "還原 單次最多步數" }).click();
    await expect
      .poll(async () => {
        const r = await ctx.request.get(
          `/api/settings/bot.max_steps?bot=${id}`,
        );
        return ((await r.json()) as { source: string }).source;
      })
      .toBe("builtin");
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("system_change_history_on_phone", async ({ browser }) => {
  const { server, ctx } = await start(browser, 390, 844, true);
  try {
    await ctx.request.put("/api/settings/provider.idle_timeout_s", {
      data: { value: 99 },
    });
    const page = await ctx.newPage();
    await page.goto("/#/manage/system");
    const box = page.getByTestId("change-history");
    await box.getByRole("button", { name: /修改紀錄/ }).click();
    await expect(box.locator("li")).toHaveCount(1);
    await expect(box).toContainText("99");
    await page.screenshot({ path: `${SCREENS}/history-system-390.png` });
    await box.getByRole("button", { name: /^還原/ }).click();
    await expect
      .poll(async () => {
        const r = await ctx.request.get(
          "/api/settings/provider.idle_timeout_s",
        );
        return ((await r.json()) as { source: string }).source;
      })
      .toBe("builtin");
  } finally {
    await ctx.close();
    await server.stop();
  }
});

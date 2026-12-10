import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, startCrashable } from "./loopHelpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-loop-resume");

// FR-chat-21, FR-loop-18
test("a restart in the middle of a tool goes on by itself, without running the tool again", async ({
  browser,
}) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "cd".repeat(32), { mode: 0o600 });
  const svc = await loopService((s) =>
    s.results === 0
      ? { call: [{ name: "wait", args: { seconds: 60 } }], say: "我先等一下。" }
      : { say: "確認過了，做完了。" },
  );
  let server = await startCrashable(DIR);
  let ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    const bot = await loopBot(ctx, "中斷Bot", svc);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("等一下再說");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".mood")).toContainText("正在使用 wait");
    const state = await ctx.storageState();
    await ctx.close();
    await server.kill();
    server = await startCrashable(DIR);
    ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
      storageState: state,
    });
    const back = await ctx.newPage();
    await back.goto(`/#/chat/${bot}`);
    // a restart goes on with the work it cut off by itself (M4-25.1, FR-loop-17); the 繼續 card
    // is only left after three cuts in a row (crates/agent/src/control/auto_resume.rs)
    await expect(back.locator(".reply .text").last()).toContainText("做完了", {
      timeout: 60_000,
    });
    await back.screenshot({ path: `${SCREENS}/loop-resume-card.png` });
    // the model was told the step may have run, and the tool was not run again
    expect(svc.seen.at(-1)?.results).toBe(1);
    expect(svc.seen.at(-1)?.toolOut).toContain("可能已經執行過");
    await expect(back.getByRole("region", { name: "被中斷" })).toHaveCount(0);
  } finally {
    await ctx.close().catch(() => {});
    await server.kill();
    await svc.stop();
  }
});

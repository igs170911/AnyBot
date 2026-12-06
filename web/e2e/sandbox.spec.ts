import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The command sandbox (#115): a block rule closes the path to commands too. */

const WORK = path.resolve(import.meta.dirname, "../../target/e2e-work");

function folder(name: string): string {
  const dir = path.join(WORK, `${name}-${Date.now()}`);
  mkdirSync(dir, { recursive: true });
  return dir;
}

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

// FR-files-6
test("a command that reads a blocked folder is stopped by the sandbox and says so", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const work = folder("sb-work");
  const secret = folder("sb-secret");
  writeFileSync(path.join(secret, "token.txt"), "TOP-SECRET-VALUE");
  writeFileSync(path.join(work, "ok.txt"), "fine-to-read");
  // A variable hides the path from the gate, so it asks; the sandbox is what stops it.
  const command = `f=${secret}/token.txt; cat "$f"; cat ok.txt`;
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return { call: [{ name: "shell", args: { command } }], say: "我來讀。" };
    return { say: "讀完了。" };
  });
  await login(context);
  const bot = await loopBot(context, "沙盒Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": work,
    "bot.permission_mode": "rules",
  });
  const rule = await context.request.post(`/api/gate/rules?bot=${bot}`, {
    data: {
      category: "file",
      action: "*",
      target: `${secret}/**`,
      result: "block",
    },
  });
  expect(rule.ok()).toBeTruthy();
  await page.goto(`/#/chat/${bot}`);
  await say(page, "讀那個檔案");
  const card = page.getByRole("region", { name: "權限核准" });
  await expect(card).toBeVisible();
  await card.getByRole("button", { name: "這次允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("讀完了");
  const out = svc.seen[1]?.toolOut ?? "";
  expect(out).toContain("Permission denied");
  expect(out).not.toContain("TOP-SECRET-VALUE");
  expect(out).toContain("fine-to-read");
  expect(out).toContain(`這是 AnyBot 沙盒擋的（規則『${secret}/**』）`);
  expect(out).toContain("不是電腦壞了");
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
  await page.locator(".step-line").click();
  await expect(page.locator(".step-result")).toContainText(
    "這是 AnyBot 沙盒擋的",
  );
  await page.screenshot({ path: `${SCREENS}/sandbox-blocked.png` });
  await svc.stop();
});

test("管理 › 系統 says which sandbox this machine has", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  await page.goto("/#/manage/system/machine");
  const status = await context.request.get("/api/gate/sandbox/status");
  const real = (await status.json()) as { available: boolean };
  const card = page.getByTestId("sandbox-card");
  await expect(card).toBeVisible();
  if (real.available) await expect(card).toContainText("沙盒裡執行");
  else await expect(card).toContainText("這台沒有沙盒");
});

// FR-gate-19
test("a machine without a sandbox shows the warning", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  await page.route("**/api/gate/sandbox/status", (route) =>
    route.fulfill({
      json: { engine: "none", available: false },
    }),
  );
  await page.goto("/#/manage/system/machine");
  const warn = page.getByTestId("sandbox-missing");
  await expect(warn).toContainText("這台沒有沙盒");
  await expect(warn).toContainText("每個指令都會先問你");
  await warn.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/sandbox-missing.png` });
});

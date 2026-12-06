import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, test } from "@playwright/test";
import { PASSWORD, realConfig, SCREENS, startServer } from "./helpers";

/** A server on an empty data folder, the way a first run looks. */
async function fresh(browser: Browser, name: string) {
  const dir = path.resolve(import.meta.dirname, `../../target/e2e-${name}`);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  return { server, ctx };
}

// FR-set-29
test("three_steps_then_chat", async ({ browser }) => {
  const husky = realConfig("husky");
  const { server, ctx } = await fresh(browser, "setup");
  try {
    const page = await ctx.newPage();
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "設定密碼" })).toBeVisible();
    await page.getByLabel("密碼", { exact: true }).fill(PASSWORD);
    await page.getByLabel("再輸入一次").fill(PASSWORD);
    await page.getByRole("button", { name: "設定" }).click();

    // step 2 survives a reload
    const title = page.getByRole("heading", { name: "接一個模型" });
    await expect(title).toBeVisible();
    await page.reload();
    await expect(title).toBeVisible();
    await expect(page.getByRole("button", { name: "下一步" })).toBeDisabled();
    await expect(page.getByText("正在找…")).toHaveCount(0, { timeout: 10_000 });
    await page.screenshot({ path: `${SCREENS}/setup-2.png` });

    await page.getByRole("button", { name: /雲端 API/ }).click();
    // the key and address boxes fill the row (a label rule once squeezed them to 40px)
    for (const label of ["金鑰", "網址"]) {
      const box = await page.getByLabel(label).boundingBox();
      expect(box?.width ?? 0).toBeGreaterThan(300);
    }
    await page.screenshot({ path: `${SCREENS}/setup-2-cloud.png` });
    await page.getByLabel("金鑰").fill(husky.key);
    await page.getByLabel("網址").fill(husky.url);
    await expect(page.getByRole("button", { name: "下一步" })).toBeDisabled();
    await page.getByRole("button", { name: "測試連線" }).click();
    await expect(page.getByText(/連上了，找到 \d+ 個模型/)).toBeVisible();
    await page.getByRole("button", { name: "下一步" }).click();

    await expect(
      page.getByRole("heading", { name: "選一個範本" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/setup-3.png` });
    await page.getByLabel("名字").fill("第一個");
    await page.getByRole("button", { name: "開始聊天" }).click();

    // last: the recovery key, once (FR-set-29)
    await expect(
      page.getByRole("heading", { name: "抄下還原金鑰" }),
    ).toBeVisible();
    await expect(
      page.getByRole("list", { name: "還原金鑰" }).locator("li"),
    ).toHaveCount(24);
    await page.screenshot({ path: `${SCREENS}/setup-4.png` });
    await page.getByRole("button", { name: "我已經存好了" }).click();

    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const box = page.getByLabel("訊息");
    await box.fill("嗨");
    await box.press("Enter");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });

    // a folder that is in use never shows the steps again
    await page.reload();
    await expect(page.getByRole("heading", { name: "選一個範本" })).toHaveCount(
      0,
    );
    await expect(page.getByLabel("訊息")).toBeVisible();
  } finally {
    await ctx.close();
    await server.stop();
  }
});

// FR-set-29
test("step_three_survives_reload_and_back_keeps_service", async ({
  browser,
}) => {
  const husky = realConfig("husky");
  const { server, ctx } = await fresh(browser, "setup-back");
  try {
    const setup = await ctx.request.post("/api/auth/setup", {
      data: { password: PASSWORD },
    });
    expect(setup.ok()).toBeTruthy();
    const made = await ctx.request.post("/api/providers", {
      data: {
        name: "甲",
        protocol: "openai",
        base_url: husky.url,
        key: husky.key,
      },
    });
    expect(made.ok()).toBeTruthy();
    const page = await ctx.newPage();
    await page.goto("/");
    await expect(
      page.getByRole("heading", { name: "選一個範本" }),
    ).toBeVisible();
    await page.getByRole("button", { name: "上一步" }).click();
    await expect(page.getByText("已經接好「甲」")).toBeVisible();
    await expect(page.getByRole("button", { name: "下一步" })).toBeEnabled();
    await page.getByRole("button", { name: "下一步" }).click();
    await expect(
      page.getByRole("heading", { name: "選一個範本" }),
    ).toBeVisible();
    // going back and forth saved nothing new
    const list = await ctx.request.get("/api/providers");
    expect(
      ((await list.json()) as { providers: unknown[] }).providers,
    ).toHaveLength(1);
  } finally {
    await ctx.close();
    await server.stop();
  }
});

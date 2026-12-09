import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, seeHow, startServer } from "./helpers";
import { writeOldFolder } from "./oldFolder";

// Its own server and data (it adds Bots, services and files), and an
// old-format folder written here — never the person's real old data.
const dir = path.resolve(import.meta.dirname, "../../target/e2e-import");
const data = path.join(dir, "data");
const old = path.join(dir, "AnyBot-old");

// wiki 22 FR-mig-2, 4, 5, 6, 7, 8
test("import the old folder: preview, import, report, again, take back", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(data, { recursive: true });
  writeFileSync(path.join(data, "master.key"), "ab".repeat(32), {
    mode: 0o600,
  });
  writeOldFolder(old);
  const server = await startServer(data);
  try {
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const page = await ctx.newPage();
    await page.goto("/#/manage/system");
    const card = page.getByTestId("backup-card");
    await card.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/import-entry-1440.png` });
    await card.getByRole("button", { name: "從舊版匯入" }).click();
    const dialog = page.getByRole("dialog");
    // (this computer may have its own old folder: it is only named, never read here)
    await expect(dialog.getByLabel("舊版的資料夾")).toBeVisible();
    await dialog.getByLabel("舊版的資料夾").fill(old);
    await page.screenshot({ path: `${SCREENS}/import-pick-1440.png` });

    await dialog.getByRole("button", { name: "預覽" }).click();
    const preview = dialog.getByTestId("import-preview");
    await expect(preview.getByText("3 段，16 則訊息")).toBeVisible();
    await expect(preview.getByText(/3 個（每個都會先問你）/)).toBeVisible();
    await expect(preview.getByText(/4 個的作者已經不在/)).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-preview-1440.png` });
    await preview.getByText("不搬的東西").click();
    await expect(
      preview.getByText("瀏覽器登入狀態，換電腦解不開"),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-preview-left-1440.png` });

    await dialog.getByRole("button", { name: "匯入", exact: true }).click();
    const report = dialog.getByTestId("import-report");
    await expect(report).toBeVisible({ timeout: 60_000 });
    await expect(report.getByText("在新版的瀏覽器重新登入網站")).toBeVisible();
    await expect(report.getByText("notes-helper")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-report-1440.png` });

    // a skill waits on its card
    await report.getByRole("button", { name: "看看" }).first().click();
    await expect(
      page.getByRole("dialog").filter({ hasText: "notes-helper" }).last(),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-skill-1440.png` });
    await page.keyboard.press("Escape");

    // the Bots are here, following the rules; the old messages show in the chat
    const bots = (await (await ctx.request.get("/api/bots")).json()).bots as {
      id: number;
      name: string;
    }[];
    const master = bots.find((b) => b.name === "Master");
    expect(master).toBeTruthy();
    await page.keyboard.press("Escape");
    await page.goto(`/#/chat/${master?.id}`);
    await expect(page.getByText("第 6 個網站的價格是")).toBeVisible();
    // the old tool lines are folded under 「看過程」; the list settles on the unread mark first
    await expect(async () => {
      await seeHow(page);
      await expect(page.getByText(/用了 browser: open/).first()).toBeVisible({
        timeout: 1_000,
      });
    }).toPass({ timeout: 15_000 });
    await page.screenshot({ path: `${SCREENS}/import-chat-1440.png` });

    // the same folder again: nothing new
    const again = await ctx.request.post("/api/import/preview", {
      data: { path: old },
    });
    expect((await again.json()).already.bot).toBe(3);

    // phone
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/manage/system");
    await page
      .getByTestId("backup-card")
      .getByRole("button", { name: "從舊版匯入" })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "看報告" })
      .click();
    await expect(page.getByTestId("import-report")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-report-390.png` });
    await page.setViewportSize({ width: 1440, height: 900 });

    // take it back, after a confirmation
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "撤銷這次匯入" })
      .click();
    const ask = page.getByRole("dialog").filter({ hasText: "撤銷這次匯入？" });
    await expect(ask).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/import-undo-1440.png` });
    await ask.getByRole("button", { name: "撤銷", exact: true }).click();
    await expect(page.getByText(/已撤銷，拿掉了/)).toBeVisible();
    const left = (await (await ctx.request.get("/api/bots")).json()).bots as {
      name: string;
    }[];
    expect(left.find((b) => b.name === "Master")).toBeFalsy();
    await ctx.close();
  } finally {
    await server.stop();
  }
});

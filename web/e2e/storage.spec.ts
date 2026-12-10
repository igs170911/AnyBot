import { randomBytes } from "node:crypto";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-storage-data");

for (const [name, width, height] of [
  ["1440", 1440, 900],
  ["phone-390", 390, 844],
] as const) {
  // FR-set-25
  test(`system_page_shows_where_data_lives_${name}`, async ({ browser }) => {
    rmSync(DIR, { recursive: true, force: true });
    mkdirSync(`${DIR}/files`, { recursive: true });
    writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
    writeFileSync(`${DIR}/files/big.bin`, Buffer.alloc(3 * 1024 * 1024));
    // large content kept by hash (FR-act-3), counted with the tool output
    mkdirSync(`${DIR}/blobs/ab`, { recursive: true });
    // random, so compressing the blobs (#687.2) cannot make it smaller
    writeFileSync(
      `${DIR}/blobs/ab/${"ab".repeat(32)}`,
      randomBytes(2 * 1024 * 1024),
    );
    const server = await startServer(DIR);
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width, height },
    });
    try {
      await login(ctx);
      const page = await ctx.newPage();
      await page.goto("/#/manage/system/machine");
      const card = page.getByTestId("storage-card");
      await expect(card.getByTestId("storage-path")).toHaveText(DIR);
      await expect(card.locator('[data-part="files"]')).toContainText("3.0 MB");
      await expect(card.locator('[data-part="database"]')).toContainText(
        /KB|MB/,
      );
      await expect(card.locator('[data-part="outputs"]')).toContainText(
        "完整提示詞（留 30 天）",
      );
      await expect(card.locator('[data-part="outputs"]')).toContainText(
        "2.0 MB",
      );
      await expect(card.locator("[data-part]")).toHaveCount(8);
      // the log files download from their own row, with request ids and no secrets
      const [dl] = await Promise.all([
        page.waitForEvent("download"),
        card
          .locator('[data-part="logs"]')
          .getByRole("link", { name: "下載" })
          .click(),
      ]);
      const log = readFileSync((await dl.path()) ?? "", "utf8");
      expect(log).toMatch(
        /request id=\S+ GET \/api\/system\/storage status=200/,
      );
      expect(log).not.toContain("e2e-password");
      await card.scrollIntoViewIfNeeded();
      await page.screenshot({ path: `${SCREENS}/storage-${name}.png` });
    } finally {
      await ctx.close();
      await server.stop();
    }
  });
}

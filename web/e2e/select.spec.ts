import { expect, test } from "@playwright/test";
import { login, makeBot, SCREENS } from "./helpers";

test("select_text_panel_on_a_phone", async ({ browser, baseURL }) => {
  const ctx = await browser.newContext({
    baseURL,
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });
  try {
    await ctx.grantPermissions(["clipboard-read", "clipboard-write"]);
    await login(ctx);
    const bot = await makeBot(ctx, "選字甲", ["husky"]);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const box = page.getByLabel("訊息");
    await box.fill("請只回這五個字，不要加任何其他字或符號：甲乙丙丁戊");
    await page.getByRole("button", { name: "送出" }).click();
    await expect(page.locator(".reply .text")).toContainText("甲乙丙丁戊", {
      timeout: 60_000,
    });

    // a long press opens the menu; 「選取文字」 puts the words in the panel
    const row = page.locator(".msg-row:not(.user)");
    const touch = { pointerType: "touch", clientX: 100, clientY: 200 };
    await row.dispatchEvent("pointerdown", touch);
    await page.getByRole("menuitem", { name: "選取文字" }).click();
    const panel = page.locator(".select-panel");
    await expect(panel.locator(".seltext")).toContainText("甲乙丙丁戊");
    const words = (await panel.locator(".seltext").textContent()) ?? "";
    await expect(page.locator(".msg-pop")).toHaveCount(0);

    // the panel is selectable and a press inside it never opens the menu
    const sel = await panel.locator(".seltext").evaluate((el) => {
      const t = el.firstChild;
      if (!t) return "";
      const r = document.createRange();
      r.setStart(t, 1);
      r.setEnd(t, 4);
      const s = window.getSelection();
      s?.removeAllRanges();
      s?.addRange(r);
      return getComputedStyle(el).userSelect;
    });
    expect(sel).toBe("text");
    await panel.locator(".seltext").dispatchEvent("pointerdown", touch);
    await page.waitForTimeout(700);
    await expect(page.locator(".msg-pop")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/p238-select-text.png` });
    await panel.getByRole("button", { name: "複製所選" }).click();
    await expect
      .poll(() => page.evaluate(() => navigator.clipboard.readText()))
      .toBe(words.slice(1, 4));

    // a press that started selecting words is not a menu press
    await page.evaluate(() => {
      const el = document.querySelector(".msg-row:not(.user) .text");
      const t = el?.firstChild?.firstChild ?? el?.firstChild;
      if (!t) return;
      const r = document.createRange();
      r.selectNodeContents(t);
      window.getSelection()?.removeAllRanges();
      window.getSelection()?.addRange(r);
    });
    await row.dispatchEvent("pointerdown", touch);
    await page.waitForTimeout(700);
    await expect(page.locator(".msg-pop")).toHaveCount(0);

    await panel.getByRole("button", { name: "完成" }).click();
    await expect(panel).toHaveCount(0);
  } finally {
    await ctx.close();
  }
});

import { writeFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import { freshDir, startServer } from "./machineHelpers";

/** Typing on a live screen: with the input method here, and with the one of that computer (INV-live-10). */

type Said = { type: string; text?: string; key?: string; there?: boolean };

test("chinese_is_typed_with_the_input_method_here_or_with_the_one_of_that_computer", async ({
  browser,
}) => {
  test.setTimeout(150_000);
  const dir = freshDir("e2e-live-ime");
  writeFileSync(`${dir}/fake-screen`, "");
  const server = await startServer(dir);
  const svc = await loopService(
    (s): Move =>
      s.results === 0
        ? { call: [{ name: "computer", args: { action: "screenshot" } }] }
        : { call: [{ name: "wait", args: { seconds: 80 } }] },
  );
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    const bot = await loopBot(ctx, "打字手", svc, {
      "bot.tools.screen": true,
      "bot.permission_mode": "allow_all",
    });
    const page = await ctx.newPage();
    const sent: Said[] = [];
    page.on("websocket", (ws) =>
      ws.on("framesent", (f) => {
        const said = JSON.parse(String(f.payload)) as Said;
        const quiet = ["held", "move", "up"].includes(said.type);
        if (typeof said.type === "string" && !quiet) sent.push(said);
      }),
    );
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("操作一下螢幕");
    await page.getByLabel("訊息").press("Enter");
    await expect
      .poll(() => svc.seen.length, { timeout: 60_000 })
      .toBeGreaterThanOrEqual(2);
    await page
      .locator(".top")
      .getByRole("button", { name: "Bot 的畫面" })
      .click();
    const drawer = page.locator(".ui-drawer");
    const img = drawer.getByLabel(/的螢幕現在的畫面/);
    await expect(img).toBeVisible({ timeout: 20_000 });
    const box = await img.boundingBox();
    if (!box) throw new Error("no picture");
    const at = (x: number, y: number) =>
      page.mouse.click(box.x + x * box.width, box.y + y * box.height);
    await at(0.4, 0.4);
    await expect(drawer.getByText("你在操作")).toBeVisible();

    // the input method here: the words being made are seen where the picture was pressed
    const cdp = await ctx.newCDPSession(page);
    await cdp.send("Input.imeSetComposition", {
      text: "你好嗎",
      selectionStart: 3,
      selectionEnd: 3,
    });
    const words = drawer.locator(".live-type[data-making]");
    await expect(words).toBeVisible();
    const seen = await words.boundingBox();
    expect(Math.abs((seen?.x ?? 0) - box.x - 0.4 * box.width)).toBeLessThan(3);
    await page.screenshot({ path: `${SCREENS}/live-ime-here.png` });
    // a press before they are done: they are typed first, once
    sent.length = 0;
    await at(0.7, 0.7);
    await expect(words).toHaveCount(0);
    await expect.poll(() => sent.length).toBeGreaterThanOrEqual(2);
    expect(sent.map((s) => s.text ?? s.type)).toEqual(["你好嗎", "down"]);

    // the input method of that computer: the keys are its, also right after the choice
    await drawer.getByText("那台電腦的輸入法").click();
    sent.length = 0;
    await page.keyboard.press("j");
    await page.keyboard.press("3");
    await page.keyboard.press("Shift");
    await drawer.getByRole("button", { name: "切換中／英" }).click();
    await page.keyboard.press("k");
    await expect.poll(() => sent.length).toBe(5);
    expect(sent.map((s) => s.key ?? s.type)).toEqual([
      "j",
      "3",
      "Shift",
      "ime",
      "k",
    ]);
    // what is pasted is still text
    await page.evaluate(() => {
      const data = new DataTransfer();
      data.setData("text", "貼上的字");
      const on = document.activeElement;
      on?.dispatchEvent(
        new ClipboardEvent("paste", { clipboardData: data, bubbles: true }),
      );
    });
    await expect.poll(() => sent.at(-1)?.text).toBe("貼上的字");
    await page.screenshot({ path: `${SCREENS}/live-ime-there.png` });
    // the picture, the choice and the foot are all in sight, also in a low window and a narrow drawer
    for (const [w, h] of [
      [1440, 900],
      [1280, 640],
      [1101, 700],
    ] as const) {
      await page.setViewportSize({ width: w, height: h });
      const ime = await drawer.locator(".live-ime").boundingBox();
      const foot = await drawer.locator(".ui-drawer-foot").boundingBox();
      const end = (ime?.y ?? 0) + (ime?.height ?? 0);
      expect(end, `${w}x${h}`).toBeLessThanOrEqual((foot?.y ?? 0) + 1);
    }
    await page.screenshot({ path: `${SCREENS}/live-ime-1101.png` });
    // it is remembered
    await page.reload();
    await page
      .locator(".top")
      .getByRole("button", { name: "Bot 的畫面" })
      .click();
    await expect(
      drawer.getByRole("radio", { name: "那台電腦的輸入法" }),
    ).toBeChecked({ timeout: 20_000 });
  } finally {
    await ctx.close();
    await svc.stop();
    await server.stop();
  }
});

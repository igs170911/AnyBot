import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import { allowAsked } from "./toolbarHelpers";

/**
 * The person's wheel and keys on the Bot's browser (#545): a fast run of the wheel stops when the hand stops,
 * and fast typing arrives whole. The page tells the test (not the Bot) where it is scrolled and what is typed.
 */

const PAGE = `<!doctype html><meta charset="utf-8"><title>長頁</title>
<textarea id="box" style="position:fixed;left:20px;top:20px;width:400px;height:100px"></textarea>
<div style="height:20000px"></div>
<script>
let n = 0;
const tell = () => navigator.sendBeacon("/report", JSON.stringify({ n: ++n, y: scrollY, text: box.value }));
addEventListener("scroll", tell);
box.addEventListener("input", tell);
</script>`;

/** `n` counts the reports in the page: beacons are separate requests and may arrive out of order. */
type Report = { at: number; n: number; y: number; text: string };

async function site() {
  const reports: Report[] = [];
  const server = createServer((req, res) => {
    if (req.url === "/report") {
      let body = "";
      req.on("data", (c) => {
        body += c;
      });
      req.on("end", () => {
        reports.push({ at: Date.now(), ...JSON.parse(body) });
        // kept in the page's order, so the last one is what the page says now
        reports.sort((a, b) => a.n - b.n);
        res.end();
      });
      return;
    }
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(PAGE);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/`,
    reports,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

/** The point of the picture over page pixel (`x`, `y`). */
async function over(page: Page, x: number, y: number) {
  const shot = page
    .locator(".ui-drawer")
    .getByRole("img", { name: /瀏覽器現在的畫面/ });
  const w = Number(await shot.getAttribute("width"));
  const h = Number(await shot.getAttribute("height"));
  const box = await shot.boundingBox();
  if (!box || !w || !h) throw new Error("no picture");
  return { x: box.x + (box.width * x) / w, y: box.y + (box.height * y) / h };
}

// FR-br-14
test("a fast run of the wheel stops with the hand, and fast typing arrives whole", async ({
  page,
  context,
}) => {
  test.setTimeout(150_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const s = await site();
  const svc = await loopService(
    (_seen, n): Move =>
      n === 0
        ? { call: [{ name: "browser", args: { action: "open", url: s.url } }] }
        : n === 1
          ? { call: [{ name: "wait", args: { seconds: 110 } }] }
          : { say: "開好了。" },
  );
  await login(context);
  const bot = await loopBot(context, "InputA", svc, { "bot.max_steps": 100 });
  try {
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("打開長頁");
    await page.getByLabel("訊息").press("Enter");
    await allowAsked(page);
    await page
      .locator(".top")
      .getByRole("button", { name: "對話選項" })
      .click();
    await page.getByRole("menuitem", { name: "Bot 的畫面" }).click();
    const drawer = page.locator(".ui-drawer");
    await expect(
      drawer.getByRole("img", { name: /瀏覽器現在的畫面/ }),
    ).toBeVisible({ timeout: 15_000 });
    // the first press (in the text box) takes the tab over
    const box = await over(page, 200, 70);
    await page.mouse.click(box.x, box.y);
    await expect(drawer).toContainText("你在操作");

    // typing as fast as the keyboard goes: every letter arrives, in order
    const words = "the quick brown fox jumps over 12345 lazy dogs";
    const typingFrom = Date.now();
    await page.keyboard.type(words, { delay: 0 });
    const typedAt = Date.now();
    await expect
      .poll(() => s.reports.at(-1)?.text, { timeout: 10_000 })
      .toBe(words);
    const whole = s.reports.find((r) => r.text === words)?.at ?? 0;
    console.log(
      `PERF typing: ${words.length} keys in ${typedAt - typingFrom} ms, whole text ${whole - typedAt} ms after the last key`,
    );
    // it keeps up with the keys: nothing waits in a queue behind them
    expect(whole - typedAt).toBeLessThan(300);

    // a touchpad's run of the wheel: 120 small turns, one every 8 ms, as a touchpad tells them
    const mid = await over(page, 600, 400);
    await page.mouse.move(mid.x, mid.y);
    await page.evaluate(
      ([x, y]) =>
        new Promise<void>((done) => {
          const el = document.querySelector(".live-drive");
          let n = 0;
          const tick = setInterval(() => {
            el?.dispatchEvent(
              new WheelEvent("wheel", {
                clientX: x,
                clientY: y,
                deltaY: 20,
                bubbles: true,
                cancelable: true,
              }),
            );
            n += 1;
            if (n === 120) {
              clearInterval(tick);
              done();
            }
          }, 8);
        }),
      [mid.x, mid.y],
    );
    const stoppedAt = Date.now();
    await page.waitForTimeout(1500);
    const after = s.reports.filter((r) => r.at > stoppedAt);
    const last = s.reports.at(-1);
    const settle = after.length ? (after.at(-1)?.at ?? 0) - stoppedAt : 0;
    console.log(
      `PERF wheel: scrollY ${last?.y}, still moving ${settle} ms after the hand stopped`,
    );
    expect(last?.y ?? 0).toBeGreaterThan(1000);
    // it stopped: nothing more comes once the hand is still
    expect(settle).toBeLessThan(300);
    const y = last?.y ?? 0;
    await page.waitForTimeout(500);
    expect(s.reports.at(-1)?.y).toBe(y);
    await page.screenshot({ path: `${SCREENS}/browser-input-1440.png` });

    // and it still answers: a turn back up moves it up
    await page.mouse.wheel(0, -600);
    await expect.poll(() => s.reports.at(-1)?.y ?? y).toBeLessThan(y);
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await page
      .getByRole("button", { name: "停止", exact: true })
      .click({ timeout: 2000 })
      .catch(() => {});
    await s.stop();
    await svc.stop();
  }
});

import {
  type BrowserContext,
  expect,
  type Locator,
  type Page,
  test,
} from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/**
 * Typing on a phone: nothing on the screen moves except the box itself. Chromium here has no
 * on-screen keyboard, so what an iPhone reports when it opens (the visible part gets shorter, the
 * page does not) is played by the test.
 */

const LONG = Array.from({ length: 40 }, (_, n) => `第 ${n + 1} 行`).join(
  "\n\n",
);
const KEYS = 336;
const TOP = 844 - KEYS;

test.use({
  viewport: { width: 390, height: 844 },
  hasTouch: true,
  isMobile: true,
});

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => {
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"]));
    const seen = Object.assign(new EventTarget(), {
      height: innerHeight,
      width: innerWidth,
      scale: 1,
      offsetTop: 0,
      offsetLeft: 0,
    });
    Object.defineProperty(window, "visualViewport", { value: seen });
  });
});

/** The keyboard takes the lowest `px` of the screen (0: it closed). */
const keyboard = (page: Page, px: number) =>
  page.evaluate((k) => {
    const seen = window.visualViewport as unknown as { height: number };
    seen.height = document.documentElement.clientHeight - k;
    window.visualViewport?.dispatchEvent(new Event("resize"));
  }, px);

const bottom = async (page: Page, what: string) => {
  const b = await page.locator(what).last().boundingBox();
  return b ? b.y + b.height : Number.NaN;
};

/** A chat on the phone with one long answer, its end in view. */
async function chat(
  page: Page,
  context: BrowserContext,
  name: string,
  run: (box: Locator) => Promise<void>,
) {
  const svc = await loopService(() => ({ say: LONG }));
  await login(context);
  const bot = await loopBot(context, name, svc);
  try {
    await page.goto(`/#/chat/${bot}`);
    const box = page.getByLabel("訊息");
    await box.fill("說長一點");
    // on a touch screen Enter starts a new line, the button sends
    await page.locator(".composer .round").last().click();
    await expect(page.locator(".reply .text")).toHaveCount(1);
    await expect(page.getByText("第 40 行")).toBeInViewport();
    await box.tap();
    await run(box);
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
}

test("the box, the newest line and the lists stay above the phone's keyboard", async ({
  page,
  context,
}) => {
  await chat(page, context, "手機鍵盤", async (box) => {
    await keyboard(page, KEYS);
    await expect.poll(() => bottom(page, ".composer")).toBeLessThan(TOP);
    await expect
      .poll(() => bottom(page, ".reply .text"))
      .toBeLessThan(await bottom(page, ".composer"));
    await page.screenshot({ path: `${SCREENS}/keyboard-open-390.png` });

    await box.pressSequentially("/");
    await expect(page.locator(".slash-list")).toBeVisible();
    // it is placed again when the Bot's skills arrive and make it longer
    await expect.poll(() => bottom(page, ".slash-list")).toBeLessThan(TOP);
    await page.screenshot({ path: `${SCREENS}/keyboard-slash-390.png` });

    await box.fill("");
    await keyboard(page, 0);
    await expect.poll(() => bottom(page, ".composer")).toBeGreaterThan(TOP);
    await expect(page.getByText("第 40 行")).toBeInViewport();
  });
});

test("typing in a box of several lines moves nothing else", async ({
  page,
  context,
}) => {
  await chat(page, context, "手機打字", async (box) => {
    await box.fill("第一行\n第二行\n第三行");
    // the box grew: let the chat settle, then watch where everything is drawn
    await page.waitForTimeout(300);
    await page.evaluate(() => {
      const w = window as unknown as {
        places: Set<string>;
        moves: number;
        pulls: number;
      };
      w.places = new Set();
      w.moves = 0;
      w.pulls = 0;
      // on an iPhone this also moves the page behind the keyboard, which cannot be seen here
      const pull = Element.prototype.scrollIntoView;
      Element.prototype.scrollIntoView = function (...how) {
        w.pulls += 1;
        pull.apply(this, how);
      };
      document.querySelector(".chat-scroll")?.addEventListener("scroll", () => {
        w.moves += 1;
      });
      const at = (s: string) =>
        [...document.querySelectorAll(s)].at(-1)?.getBoundingClientRect()
          .bottom;
      const look = () => {
        w.places.add(`${at(".reply .text")} ${at(".composer")}`);
        requestAnimationFrame(look);
      };
      look();
    });
    await box.pressSequentially("abcdefgh", { delay: 40 });
    const got = await page.evaluate(() => {
      const w = window as unknown as {
        places: Set<string>;
        moves: number;
        pulls: number;
      };
      return { places: w.places.size, moves: w.moves, pulls: w.pulls };
    });
    await page.screenshot({ path: `${SCREENS}/keyboard-typing-390.png` });
    expect(got).toEqual({ places: 1, moves: 0, pulls: 0 });
  });
});

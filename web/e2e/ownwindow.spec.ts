import { expect, type Page, test, type WebSocketRoute } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/**
 * 「在我的電腦上開這頁，我自己登入」 (#550). A real window on the desktop of the computer that runs the tests
 * must not open, so the server's answers about the Bot's browser (its live view, whether it can open on
 * this computer, the window itself) are stood in for; the window and the hand-back are tested in Rust
 * (crates/browser/tests/web/person.rs, crates/server/src/api/browser/tests.rs).
 */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

/** The Bot needs the person to log in: it asks, then goes on with the answer. */
const asking = (s: Seen) =>
  s.results === 0
    ? {
        call: [
          {
            name: "ask_user",
            args: {
              question: "蝦皮要登入，請你登入後告訴我",
              choices: ["我完成了", "跳過"],
            },
          },
        ],
        say: "要先登入。",
      }
    : { say: "好，接著做。" };

const HOST = { id: 1, name: "studio", is_host: true };
const SHOP = {
  live: true,
  url: "https://shopee.tw/buyer/login",
  title: "登入｜蝦皮購物",
  taken: false,
  tabs: [
    {
      id: "t1",
      title: "登入｜蝦皮購物",
      url: "https://shopee.tw/buyer/login",
      current: true,
    },
  ],
};

// #550
test("the question card and the menu offer the person's own window, and while it is open the picture says so", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(asking);
  await login(context);
  const bot = await loopBot(context, "購物小幫手", svc);
  let own = false;
  const opened: unknown[] = [];
  await page.route("**/api/threads/*/live", (r) =>
    r.fulfill({
      json: {
        current: "browser",
        browser: { machine: HOST, taken: own, desktop: true, own_window: own },
        screen: null,
        sources: [{ id: "browser", kind: "browser", ok: true }],
      },
    }),
  );
  await page.route("**/api/threads/*/browser/own-window", (r) => {
    opened.push(r.request().postDataJSON());
    own = true;
    return r.fulfill({ json: { ok: true } });
  });
  await page.routeWebSocket("**/browser/live", (ws: WebSocketRoute) => {
    ws.send(JSON.stringify(own ? { live: false, own_window: true } : SHOP));
  });
  try {
    await page.goto(`/#/chat/${bot}`);
    await say(page, "幫我在蝦皮買東西");
    const card = page.getByRole("region", { name: "購物小幫手 問你" });
    const choice = card.getByRole("button", {
      name: "在我的電腦上開這頁，我自己登入",
    });
    await expect(choice).toBeVisible();
    const drawer = page.locator(".ui-drawer");
    await expect(drawer.getByRole("textbox", { name: "網址" })).toHaveValue(
      SHOP.url,
    );
    await page.screenshot({ path: `${SCREENS}/own-window-card-1440.png` });
    // the same thing is the last line of the menu of the Bot's browser
    await drawer.getByRole("button", { name: "分頁（1）" }).click();
    await expect(
      page.getByRole("menuitem", { name: "在我的電腦上開這頁，我自己登入" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/own-window-menu-1440.png` });
    await page.keyboard.press("Escape");
    await choice.click();
    await expect
      .poll(() => opened)
      .toEqual([{ answer: "我在自己的視窗登入好了" }]);
    // the card waits: closing the window answers it
    await expect(card).toBeVisible();
    await page.reload();
    await expect(
      page.getByText("你在自己的視窗登入中，關掉那個視窗就交還給 Bot").first(),
    ).toBeVisible();
    await expect(page.getByRole("button", { name: "交還給 Bot" })).toHaveCount(
      0,
    );
    await page.screenshot({ path: `${SCREENS}/own-window-open-1440.png` });
    await page
      .getByRole("region", { name: "購物小幫手 問你" })
      .getByRole("button", { name: "我完成了" })
      .click();
    await expect(page.locator(".reply .text").last()).toContainText("接著做");
  } finally {
    await svc.stop();
  }
});

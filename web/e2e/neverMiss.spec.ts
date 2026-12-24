import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** What needs the person is one click away, and says why (docs/UI.md 第十一節). */

const QUESTION = "這份報價要寄給哪一位？";

const asking = (s: Seen) =>
  s.user.includes("別的事")
    ? { say: "別的事做好了。" }
    : s.results === 0
      ? {
          call: [
            {
              name: "ask_user",
              args: { question: QUESTION, choices: ["王先生", "陳小姐"] },
            },
          ],
          say: "寄之前先問一下。",
        }
      : { say: "好，寄給陳小姐了。" };

async function newThread(context: BrowserContext, bot: number) {
  const r = await context.request.post(`/api/bots/${bot}/threads`, {
    data: {},
  });
  return ((await r.json()) as { id: number }).id;
}

async function say(context: BrowserContext, thread: number, text: string) {
  const r = await context.request.post(`/api/threads/${thread}/messages`, {
    data: { text, mode: "queue", client_id: crypto.randomUUID() },
  });
  expect(r.ok()).toBe(true);
}

const row = (page: Page, name: string) =>
  page.locator(".rail li").filter({ hasText: name });

test("a Bot that waits says so, opens the conversation it is about, and the answer ends it", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await loopService(asking);
  const bot = await loopBot(context, "報價員", svc);
  const waiting = await newThread(context, bot);
  await say(context, waiting, "寄報價單");
  const newer = await newThread(context, bot);
  await say(context, newer, "別的事");
  await page.goto(`/#/chat/${bot}/${newer}`);
  await expect(page.getByText("別的事做好了。").first()).toBeVisible();
  const says = row(page, "報價員").getByText("等你回答");
  // the Bot is open, but on another conversation: it still says so
  await expect(says).toBeVisible();
  await page.goto("/#/outputs");
  await page.screenshot({ path: `${SCREENS}/never-miss-dot.png` });

  await row(page, "報價員").getByRole("link").click();
  await expect(page).toHaveURL(new RegExp(`/chat/${bot}/${waiting}$`));
  await expect(page.getByText(QUESTION)).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/never-miss-card.png` });
  await page.getByRole("button", { name: "陳小姐" }).click();
  await expect(page.getByText("好，寄給陳小姐了。").first()).toBeVisible();
  await expect(says).toHaveCount(0);
  await expect(page.getByText("還沒有回覆")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/never-miss-answered.png` });
  await svc.stop();
});

test("a Bot that could not finish says so until it is looked at", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await fakeService({ fail: true });
  const bot = await makeBot(context, "壞掉的", [svc]);
  await page.goto("/#/outputs");
  const thread = await newThread(context, bot);
  await say(context, thread, "做這件");
  const says = row(page, "壞掉的").getByText("沒做完");
  await expect(says).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/never-miss-failed.png` });
  await row(page, "壞掉的").getByRole("link").click();
  await expect(page).toHaveURL(new RegExp(`/chat/${bot}/${thread}$`));
  // looked at: the conversation is on the screen, not only its address
  await expect(page.locator(".bubble")).toHaveText("做這件");
  await expect(says).toHaveCount(0);
  await page.goto("/#/outputs");
  await expect(says).toHaveCount(0);
  await svc.stop();
});

test("on a phone everything to tap is at least 44px", async ({ browser }) => {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });
  await login(context);
  const svc = await fakeService({ say: "好的。" });
  const bot = await makeBot(context, "手機幫手", [svc]);
  const page = await context.newPage();
  await say(context, await newThread(context, bot), "在嗎");
  for (const at of [
    "/",
    `/chat/${bot}`,
    `/manage/bot/${bot}`,
    "/outputs",
    "/memory",
  ]) {
    await page.goto(`/#${at}`);
    if (at.startsWith("/chat"))
      await expect(page.getByText("好的。").first()).toBeVisible();
    await expect(page.getByRole("button").first()).toBeVisible();
    // what shows is what counts: a small thing may reach further than it looks (::after)
    const small = () =>
      page.evaluate(() =>
        [...document.querySelectorAll("button, nav a, [role=switch]")].flatMap(
          (e) => {
            const r = e.getBoundingClientRect();
            const a = getComputedStyle(e, "::after");
            const reach = a.position === "absolute";
            const w = Math.max(r.width, reach ? Number.parseFloat(a.width) : 0);
            const h = Math.max(
              r.height,
              reach ? Number.parseFloat(a.height) : 0,
            );
            const seen = r.width > 0 && r.top < innerHeight && r.right > 0;
            return seen && (w < 44 || h < 44)
              ? [`${e.className} ${Math.round(w)}x${Math.round(h)}`]
              : [];
          },
        ),
      );
    await expect.poll(small, { message: at }).toEqual([]);
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - innerWidth,
    );
    expect(wide).toBeLessThanOrEqual(0);
    await page.screenshot({
      path: `${SCREENS}/never-miss-phone${at.replaceAll("/", "-").replace(/-?\d+/g, "")}.png`,
    });
  }
  await context.close();
  await svc.stop();
});

import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import {
  type Browser,
  type BrowserContext,
  type BrowserContextOptions,
  expect,
  test,
} from "@playwright/test";
import {
  fakeService,
  login,
  makeBot,
  SCREENS,
  startServer,
  type TestServer,
} from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** 「現在」: what needs the person comes first, and is dealt with on that page (docs/UI.md 第十一節). */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-now-data");
const DESK: BrowserContextOptions = { viewport: { width: 1440, height: 900 } };
const PHONE: BrowserContextOptions = {
  viewport: { width: 390, height: 844 },
  hasTouch: true,
  isMobile: true,
};

// where AnyBot opens depends on everything that waits, so these have a server of their own
let server: TestServer;

test.beforeEach(async () => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ef".repeat(32), { mode: 0o600 });
  server = await startServer(DIR);
});

test.afterEach(async () => {
  await server.stop();
});

async function open(browser: Browser, as: BrowserContextOptions) {
  const context = await browser.newContext({ baseURL: server.url, ...as });
  await login(context);
  return context;
}

async function say(context: BrowserContext, bot: number, text: string) {
  const r = await context.request.post(`/api/bots/${bot}/threads`, {
    data: {},
  });
  const { id } = (await r.json()) as { id: number };
  const sent = await context.request.post(`/api/threads/${id}/messages`, {
    data: { text, mode: "queue", client_id: crypto.randomUUID() },
  });
  expect(sent.ok()).toBe(true);
  return id;
}

/** A Bot that asks one question, and one that needs a permission. */
async function twoThatWait(context: BrowserContext) {
  const asks = await loopService((s) =>
    s.results === 0
      ? {
          call: [
            {
              name: "ask_user",
              args: {
                question: "這份報價要寄給哪一位？",
                choices: ["王先生", "陳小姐"],
              },
            },
          ],
        }
      : { say: "好，寄給陳小姐了。" },
  );
  const needs = await loopService((s) =>
    s.results === 0
      ? { call: [{ name: "now", args: {} }] }
      : { say: "三點十分。" },
  );
  await say(context, await loopBot(context, "報價員", asks), "寄報價單");
  const clock = await loopBot(context, "時鐘", needs, {
    "bot.permission_mode": "ask_all",
  });
  await say(context, clock, "現在幾點");
  return async () => {
    await asks.stop();
    await needs.stop();
  };
}

test("AnyBot opens on what waits, and one click there settles it", async ({
  browser,
}) => {
  const context = await open(browser, DESK);
  const stop = await twoThatWait(context);
  const page = await context.newPage();
  await expect
    .poll(async () => {
      const r = await context.request.get("/api/now");
      return ((await r.json()) as { waiting: unknown[] }).waiting.length;
    })
    .toBe(2);
  await page.goto("/");
  await expect(page).toHaveURL(/#\/now$/);
  const entry = page.getByRole("link", { name: /^現在/ });
  await expect(entry).toContainText("2");
  const question = page.getByRole("region", { name: "報價員 問你" });
  const permission = page.getByRole("region", { name: "權限核准" });
  await expect(question).toBeVisible();
  await expect(permission).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/now-waiting.png` });

  await question.getByRole("button", { name: "陳小姐" }).click();
  await expect(question).toHaveCount(0);
  await permission.getByRole("button", { name: "這次允許" }).click();
  await expect(permission).toHaveCount(0);
  await expect(page.getByText("好，寄給陳小姐了。").first()).toBeVisible();
  await expect(page.getByText("三點十分。").first()).toBeVisible();
  await expect(entry).not.toContainText(/\d/);
  // it was all done here
  await expect(page).toHaveURL(/#\/now$/);
  await page.screenshot({ path: `${SCREENS}/now-settled.png` });
  await context.close();
  await stop();
});

test("with nothing to decide AnyBot opens on the last Bot, and what failed can be tried again on 「現在」", async ({
  browser,
}) => {
  const context = await open(browser, DESK);
  const good = await fakeService({ say: "做好了。" });
  await makeBot(context, "第一個", [good]);
  const last = await makeBot(context, "第二個", [good]);
  const page = await context.newPage();
  await page.goto(`/#/chat/${last}`);
  await expect(page.getByLabel("訊息")).toBeVisible();
  await expect
    .poll(async () => {
      const r = await context.request.get("/api/settings/device.last_bot");
      return ((await r.json()) as { value: unknown }).value;
    })
    .toBe(last);
  await page.goto("about:blank");
  await page.goto("/");
  await expect(page).toHaveURL(new RegExp(`#/chat/${last}(/\\d+)?$`));

  // it fails while nobody looks: AnyBot opens on it
  const bad = await fakeService({ fail: true });
  const broken = await makeBot(context, "壞掉的", [bad]);
  await page.goto("about:blank");
  await say(context, broken, "做這件");
  const failedAt = async () => {
    const r = await context.request.get("/api/now");
    const { recent } = (await r.json()) as {
      recent: { error: unknown; ended_ms: number }[];
    };
    return recent.find((t) => t.error)?.ended_ms ?? 0;
  };
  await expect.poll(failedAt).toBeGreaterThan(0);
  await page.goto("/");
  await expect(page).toHaveURL(/#\/now$/);
  await expect(page.getByText("沒做完").first()).toBeVisible();
  const first = await failedAt();
  await page.getByRole("button", { name: "重試" }).click();
  await expect.poll(failedAt).toBeGreaterThan(first);

  // new work starts here too
  await page.getByRole("button", { name: "交給誰" }).click();
  await page.getByRole("option", { name: "第一個" }).click();
  await page.getByRole("textbox", { name: "要做什麼？" }).fill("整理名單");
  await page.getByRole("textbox", { name: "要做什麼？" }).press("Enter");
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
  await expect(page.getByText("做好了。").first()).toBeVisible();
  await context.close();
  await good.stop();
  await bad.stop();
});

test("a phone has the same page one tap away, with everything on it big enough", async ({
  browser,
}) => {
  const context = await open(browser, PHONE);
  const stop = await twoThatWait(context);
  const page = await context.newPage();
  await page.goto("/#/now");
  const question = page.getByRole("region", { name: "報價員 問你" });
  await expect(question).toBeVisible();
  await expect(page.getByRole("region", { name: "權限核准" })).toBeVisible();
  const small = await page.evaluate(() =>
    [...document.querySelectorAll("button, nav a")].flatMap((e) => {
      const r = e.getBoundingClientRect();
      const a = getComputedStyle(e, "::after");
      const reach = a.position === "absolute";
      const w = Math.max(r.width, reach ? Number.parseFloat(a.width) : 0);
      const h = Math.max(r.height, reach ? Number.parseFloat(a.height) : 0);
      // the closed drawer sits left of the screen; a size on a fraction of a pixel counts as the whole one
      return r.width > 0 && r.right > 0 && (w < 43.5 || h < 43.5)
        ? [`${e.className} ${Math.round(w)}x${Math.round(h)}`]
        : [];
    }),
  );
  expect(small).toEqual([]);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390);
  await page.screenshot({ path: `${SCREENS}/now-phone.png` });
  const tabs = page.locator(".ph-tabs");
  await tabs.getByRole("link", { name: "Bot", exact: true }).tap();
  // the list says it waits, with a dot that has a size
  const waits = page
    .locator(".ph-row", { hasText: "報價員" })
    .getByRole("img", { name: "等你回答" });
  await expect
    .poll(async () => (await waits.boundingBox())?.width ?? 0)
    .toBe(8);
  await tabs.getByRole("link", { name: /^現在/ }).tap();
  await question.getByRole("button", { name: "陳小姐" }).tap();
  await expect(question).toHaveCount(0);

  await tabs.getByRole("link", { name: "Bot", exact: true }).tap();
  // going there by hand stays there, though something still waits
  await expect(page).toHaveURL(/#\/$/);
  await expect(page.getByText("報價員").first()).toBeVisible();
  await tabs.getByRole("link", { name: /^現在/ }).tap();
  await expect(page).toHaveURL(/#\/now$/);
  await context.close();
  await stop();
});

type Listed = Record<
  "todo" | "running" | "recent",
  { thread_id: number; text: string }[]
>;

test("work is written down, dragged to the right to start, back to stop, and put away when done", async ({
  browser,
}) => {
  const context = await open(browser, DESK);
  // the first piece of work takes until it is stopped
  const service = await fakeService({ hold: true });
  await makeBot(context, "小幫手", [service]);
  const now = async () =>
    (await (await context.request.get("/api/now")).json()) as Listed;
  const page = await context.newPage();
  await page.goto("/#/now");
  await page.getByRole("button", { name: "交給誰" }).click();
  await page.getByRole("option", { name: "小幫手" }).click();
  const box = page.getByRole("textbox", { name: "要做什麼？" });
  for (const text of ["慢慢整理名單", "訂下週的會議室，十個人，要有投影機"]) {
    await box.fill(text);
    await page.getByRole("button", { name: "先放著" }).click();
    await expect(box).toHaveValue("");
  }
  const column = (name: string) =>
    page.getByRole("region", { name, exact: true });
  const todo = column("還沒做");
  const running = column("正在做");
  const card = page.locator(".now-card", { hasText: "慢慢整理名單" });
  await expect(todo.locator(".now-card")).toHaveCount(2);
  await page.screenshot({ path: `${SCREENS}/board-todo.png` });

  await card.dragTo(running);
  await expect(running.locator(".now-card")).toHaveCount(1);
  await expect(todo.locator(".now-card")).toHaveCount(1);
  await expect.poll(async () => (await now()).running.length).toBe(1);

  await running.locator(".now-card").dragTo(todo);
  await expect(todo.locator(".now-card")).toHaveCount(2);
  await expect.poll(async () => (await now()).running.length).toBe(0);
  const back = (await now()).todo.find((w) => w.text.includes("接著"));
  expect(back).toBeTruthy();
  await expect(page).toHaveURL(/#\/now$/);

  await todo.locator(".now-card", { hasText: "接著" }).dragTo(running);
  const yours = column("等你");
  await expect(yours.getByText("你好，這是回答")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/board.png` });
  await yours.getByRole("button", { name: "完成" }).click();
  await expect(yours.getByText("你好，這是回答")).toHaveCount(0);
  await page.getByRole("button", { name: "復原" }).click();
  await expect(yours.getByText("你好，這是回答")).toBeVisible();

  // on a phone the same work is one under the other, with a button to start
  const phone = await open(browser, PHONE);
  const small = await phone.newPage();
  await small.goto("/#/now");
  await expect(small.getByRole("heading", { level: 2 })).toHaveText([
    "等你",
    "還沒做",
    "記得做",
  ]);
  await small.screenshot({ path: `${SCREENS}/board-phone.png` });
  await small.getByRole("button", { name: /^開始：訂下週/ }).tap();
  await expect(small.getByRole("heading", { name: "還沒做" })).toHaveCount(0);
  await expect.poll(async () => (await now()).recent.length).toBe(2);
  // the other window follows by itself
  await expect(todo.locator(".now-card")).toHaveCount(0);
  await expect(yours.getByRole("button", { name: "完成" })).toHaveCount(2);
  await phone.close();
  await context.close();
  await service.stop();
});

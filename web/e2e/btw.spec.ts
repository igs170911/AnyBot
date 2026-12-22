import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move, type Seen } from "./loopHelpers";

/** `/btw`: a question beside the work. The work goes on, and nothing of it is kept in the chat. */

const BESIDE = "【旁問】";
const DONE = "週報整理好了，放在工作資料夾。";

/** The work takes a while; a side question is answered at once. */
const working = (s: Seen): Move => {
  if (!s.system.includes(BESIDE)) return { say: DONE, delay: 8000 };
  return s.user.includes("還要多久")
    ? { say: "大概再兩分鐘。" }
    : { say: "正在整理**本週的三件事**，做到第二件。" };
};

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

test("a side question is answered while the work goes on, and is gone after a reload", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(working);
  await login(context);
  const bot = await loopBot(context, "旁問Bot", svc);
  await page.goto(`/#/chat/${bot}`);

  // the commands stand first in the 「/」 menu
  await page.getByLabel("訊息").fill("/");
  const menu = page.getByRole("list", { name: "技能" });
  for (const [i, name] of ["btw", "goal", "plan", "check"].entries())
    await expect(menu.getByRole("listitem").nth(i)).toContainText(name);
  await page.screenshot({ path: `${SCREENS}/btw-menu.png` });

  await say(page, "整理這週的週報");
  const stop = page.getByRole("button", { name: "停止", exact: true });
  await expect(stop).toBeVisible();
  await say(page, "/btw 做到哪了？");
  const card = page.getByRole("region", { name: "旁問" });
  await expect(card).toContainText("做到第二件");
  await expect(card.locator("strong")).toHaveText("本週的三件事");
  await card.getByLabel("接著問").fill("還要多久？");
  await card.getByLabel("接著問").press("Enter");
  await expect(card).toContainText("大概再兩分鐘");
  // the work was neither stopped nor given a message
  await expect(stop).toBeVisible();
  await expect(page.locator(".queued")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/btw.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(card).toBeInViewport();
  await page.screenshot({ path: `${SCREENS}/btw-phone.png` });
  await page.setViewportSize({ width: 1440, height: 900 });

  await expect(page.locator(".reply .text").last()).toContainText(DONE, {
    timeout: 20_000,
  });
  // an answer can be taken into the conversation
  await card.getByRole("button", { name: "帶進對話" }).last().click();
  await expect(page.getByText("回覆 旁問的回答")).toBeVisible();

  await page.reload();
  await expect(page.locator(".reply .text").last()).toContainText(DONE);
  await expect(card).toHaveCount(0);
  await expect(page.getByText("做到哪了")).toHaveCount(0);

  const beside = svc.seen.filter((s) => s.system.includes(BESIDE));
  expect(beside).toHaveLength(2);
  expect(beside.every((s) => s.tools.length === 0)).toBeTruthy();
  expect(beside[0]?.user).toContain("整理這週的週報");
  // the next turn knows nothing of it
  await say(page, "謝謝");
  await expect.poll(() => svc.seen.at(-1)?.user.includes("謝謝")).toBeTruthy();
  expect(svc.seen.at(-1)?.user).not.toContain("做到哪了");
  await context.request.post(`/api/bots/${bot}/stop`);
  await svc.stop();
});

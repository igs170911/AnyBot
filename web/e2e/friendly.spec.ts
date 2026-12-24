import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** What makes a first-time person get stuck: what a Bot cannot do, what a level means, what to do next. */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};
const shot = (page: Page, name: string) =>
  page.screenshot({ path: path.join(SCREENS, `friendly-${name}.png`) });
const SIZES = [
  { tag: "1440", width: 1440, height: 900 },
  { tag: "390", width: 390, height: 844 },
];

test("an_answer_offers_what_to_do_next_and_a_checklist_is_sent_back", async ({
  page,
  context,
}) => {
  await login(context);
  const svc = await loopService((_s, n) => ({
    say:
      n === 0
        ? "找到三份報價，要處理哪幾份？\n\n- [ ] 三月的報價\n- [ ] 四月的報價\n- [x] 五月的報價（已寄出）\n\n```next\n做成比較表\n只看最便宜的\n```"
        : "好，做好了。",
  }));
  try {
    const bot = await loopBot(context, "報價助理", svc);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    await say(page, "幫我找報價");
    const chips = page.locator(".reply .send-chips button");
    await expect(chips).toHaveText(["做成比較表", "只看最便宜的"]);
    await expect(page.locator(".reply")).not.toContainText("next");
    const box = page.getByRole("checkbox", { name: "四月的報價" });
    for (const s of SIZES) {
      await page.setViewportSize({ width: s.width, height: s.height });
      await box.check();
      const send = page.getByRole("button", { name: "送出勾選的（1）" });
      await expect(send).toBeVisible();
      await shot(page, `next-${s.tag}`);
    }
    await page.getByRole("button", { name: "送出勾選的（1）" }).click();
    await expect.poll(() => svc.seen.length).toBe(2);
    expect(svc.seen[1]?.user).toContain("我勾了：\\n- 四月的報價");
    expect(svc.seen[1]?.user).not.toContain("五月");
    // an older answer offers nothing
    await expect(page.locator(".reply").last()).toContainText("好，做好了。");
    await expect(chips).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("pressing_what_is_next_says_it", async ({ page, context }) => {
  await login(context);
  const svc = await loopService((_s, n) => ({
    say: n === 0 ? "寫好了。\n\n```next\n再短一點\n```" : "短版在這。",
  }));
  try {
    const bot = await loopBot(context, "寫手", svc);
    await page.goto(`/#/chat/${bot}`);
    await say(page, "寫一段");
    await page.getByRole("button", { name: "再短一點" }).click();
    await expect(page.locator(".bubble").last()).toContainText("再短一點");
    await expect(page.locator(".reply").last()).toContainText("短版在這。");
  } finally {
    await svc.stop();
  }
});

// INV-ability-1
test("a_bot_without_file_access_links_to_where_it_is_opened", async ({
  page,
  context,
}) => {
  await login(context);
  let link = "";
  const svc = await loopService((s) => {
    link = /\(#\/manage\/bot\/\d+\/can\)/.exec(s.system)?.[0] ?? "";
    return s.tools.includes("shell")
      ? { say: "看得到檔案了。" }
      : { say: `這件事要用「檔案與指令」，現在是關著的。[去設定]${link}` };
  });
  try {
    const bot = await loopBot(context, "檔案助理", svc);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    await say(page, "整理下載資料夾");
    const open = page.locator(".reply").getByRole("link", { name: "去設定" });
    await expect(open).toBeVisible();
    await shot(page, "closed-1440");
    await open.click();
    await expect(page).toHaveURL(new RegExp(`#/manage/bot/${bot}/can$`));
    const off = page.getByText("碰不到這台電腦上的檔案");
    await expect(off).toBeInViewport();
    for (const s of SIZES) {
      await page.setViewportSize({ width: s.width, height: s.height });
      await page.goBack();
      await expect(open).toBeVisible();
      await open.click();
      await expect(off).toBeInViewport();
      await shot(page, `levels-${s.tag}`);
    }
    await page
      .getByRole("group", { name: "檔案與指令 權限" })
      .getByText("工作區")
      .click();
    await expect(page.getByText(/工作資料夾裡可以直接改和刪；/)).toBeVisible();
    await page.goto(`/#/chat/${bot}`);
    await say(page, "好了");
    await expect(page.locator(".reply").last()).toContainText("看得到檔案了");
    // nothing about files is said any more once they are open
    expect(svc.seen.at(-1)?.system).not.toMatch(/沒打開的能力】[^。]*檔案/);
  } finally {
    await svc.stop();
  }
});

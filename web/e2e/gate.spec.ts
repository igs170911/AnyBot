import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The permission gate: the approval card, the rules page, 試試看 and the mode. */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

/** Every other request asks for `now`; the ones in between answer. */
const ask =
  (answer: string) =>
  (_s: unknown, n: number): Move =>
    n % 2 === 0
      ? { call: [{ name: "now", args: {} }], say: "我來看看。" }
      : { say: answer };

const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

async function openSteps(page: Page) {
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
}

// FR-chat-13, FR-chat-17, FR-gate-12, FR-gate-13
test("a call nobody covers asks; Enter does nothing; allow once runs it", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(ask("收到時間了。"));
  await login(context);
  const bot = await loopBot(context, "守門甲", svc, {
    "bot.permission_mode": "ask_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(card(page)).toBeVisible();
  await expect(card(page)).toContainText("守門甲 想看現在的時間");
  await expect(card(page)).toContainText("全部問我");
  await expect(card(page)).toContainText("主機");
  await expect(page.locator(".mood")).toContainText("等你決定");
  await page.screenshot({ path: `${SCREENS}/gate-card.png` });
  // only a click presses a button (FR-gate-13)
  const allow = card(page).getByRole("button", { name: "這次允許" });
  await allow.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  await expect(card(page)).toBeVisible();
  await allow.click();
  await expect(page.locator(".reply .text").last()).toContainText("收到時間");
  await expect(card(page)).toHaveCount(0);
  expect(svc.seen[1]?.toolOut).toContain("UTC");
  await openSteps(page);
  await expect(page.locator(".step-decision")).toContainText("這次允許");
  await svc.stop();
});

// FR-chat-17, FR-gate-16
test("refusing tells the model; the same call is not asked again", async ({
  page,
  context,
}) => {
  const svc = await loopService((s, n) =>
    n === 0 || (n === 1 && !s.toolOut.includes("拒"))
      ? { call: [{ name: "now", args: {} }] }
      : n === 1
        ? { call: [{ name: "now", args: {} }] }
        : { say: "好吧，不查了。" },
  );
  await login(context);
  const bot = await loopBot(context, "守門乙", svc, {
    "bot.permission_mode": "ask_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await card(page).getByRole("button", { name: "這次拒絕" }).click();
  // the model asks for the very same call again: refused without a new card
  await expect(page.locator(".reply .text").last()).toContainText("不查了");
  expect(svc.seen[1]?.toolOut).toContain("refused");
  expect(svc.seen[2]?.toolOut).toContain("already refused");
  await openSteps(page);
  await expect(page.locator(".step-line").first()).toContainText("被拒絕");
  await svc.stop();
});

test("always allow shows the drafted rule, grows it, and the next call is not asked", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(ask("好了。"));
  await login(context);
  const bot = await loopBot(context, "守門丙", svc);
  // the template allows `now`; take that rule away so the call has no rule
  const list = await context.request.get(`/api/gate/rules?bot=${bot}`);
  const rules = (
    (await list.json()) as {
      rules: { id: number; target: string; category: string }[];
    }
  ).rules;
  const mine = rules.find((r) => r.category === "tool" && r.target === "now");
  expect(mine).toBeTruthy();
  await context.request.delete(`/api/gate/rules/${mine?.id}`);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(card(page)).toContainText("沒有符合的規則");
  await card(page).getByRole("button", { name: "永遠允許這類" }).click();
  const target = card(page).getByRole("textbox", { name: "對象" });
  await expect(target).toHaveValue("now");
  await page.screenshot({ path: `${SCREENS}/gate-card-rule.png` });
  await card(page).getByRole("button", { name: "存成規則並允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("好了");
  const after = await context.request.get(`/api/gate/rules?bot=${bot}`);
  const grown = (
    (await after.json()) as {
      rules: { target: string; result: string; category: string }[];
    }
  ).rules;
  expect(
    grown.some(
      (r) =>
        r.category === "tool" && r.target === "now" && r.result === "allow",
    ),
  ).toBe(true);
  // the next call runs at once
  await say(page, "再問一次");
  await expect(page.locator(".reply .text")).toHaveCount(2);
  await expect(card(page)).toHaveCount(0);
  await expect.poll(() => svc.seen.length).toBe(4);
  await svc.stop();
});

test("the card on a phone", async ({ page, context }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const svc = await loopService(ask("好了。"));
  await login(context);
  const bot = await loopBot(context, "守門丁", svc, {
    "bot.permission_mode": "ask_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(card(page)).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/gate-card-phone.png` });
  await card(page).getByRole("button", { name: "這次允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("好了");
  await svc.stop();
});

// FR-gate-21, FR-files-2, FR-bot-17
test("the rules page: list, add, switch off, delete, and 試試看", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(ask("好了。"));
  await login(context);
  const bot = await loopBot(context, "守門戊", svc);
  await page.goto(`/#/manage/bot/${bot}/rules`);
  const panel = page.getByRole("region", { name: "規則清單" });
  await expect(panel).toBeVisible();
  await expect(panel.locator(".gate-rule").first()).toBeVisible();
  await expect(panel).toContainText("~/.ssh/**");
  await expect(panel).toContainText("{工作資料夾}/**");
  await panel.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/gate-rules.png` });
  // add
  await panel.getByRole("button", { name: "新增規則" }).click();
  const dlg = page.getByRole("dialog", { name: "新增規則" });
  await dlg.getByRole("button", { name: "類別" }).click();
  await page.getByRole("option", { name: "指令", exact: true }).click();
  await dlg.getByLabel("對象").fill("make");
  await dlg.getByRole("button", { name: "結果" }).click();
  await page.getByRole("option", { name: "允許", exact: true }).click();
  await dlg.getByRole("button", { name: "儲存" }).click();
  const row = panel.locator(".gate-rule", { hasText: "make" });
  await expect(row).toBeVisible();
  // switch off, then delete
  await row.getByRole("switch").click();
  await expect(row).toHaveAttribute("data-off", "true");
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: /刪除/ }).click();
  await expect(row).toHaveCount(0);
  // 試試看
  const box = panel.getByRole("region", { name: "試試看" });
  await box.getByRole("textbox", { name: "試試看" }).fill("cat ~/.ssh/id_rsa");
  await box.getByRole("button", { name: "判斷" }).click();
  await expect(box).toContainText("會被擋");
  await expect(box).toContainText("~/.ssh/**");
  await box.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/gate-try.png` });
  await box.getByRole("textbox", { name: "試試看" }).fill("ls");
  await box.getByRole("button", { name: "判斷" }).click();
  await expect(box).toContainText("會直接允許");
  await box.getByRole("textbox", { name: "試試看" }).fill("bash run.sh");
  await box.getByRole("button", { name: "判斷" }).click();
  await expect(box).toContainText("沒辦法分析");
  await svc.stop();
});

// FR-gate-1, FR-bot-17
test("the mode is changed on the Bot page; the drawer only shows it", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(ask("跑完了。"));
  await login(context);
  const bot = await loopBot(context, "守門己", svc);
  await page.goto(`/#/manage/bot/${bot}`);
  await page.getByText("全部放行", { exact: true }).click();
  const warning = page.getByText("這個 Bot 正在全部放行");
  await expect(warning).toBeVisible();
  await warning.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/gate-mode.png` });
  // in the chat the drawer shows the mode but cannot change it
  await page.goto(`/#/chat/${bot}`);
  await page.getByRole("button", { name: "Bot 設定" }).click();
  const drawer = page.getByRole("dialog", { name: "Bot 設定" });
  await expect(drawer.locator("[data-mode]")).toContainText("全部放行");
  await expect(drawer.getByRole("radio", { name: "全部問我" })).toHaveCount(0);
  await drawer.getByRole("link", { name: "到管理頁改" }).click();
  await expect(page).toHaveURL(new RegExp(`#/manage/bot/${bot}$`));
  // allow-all: no card, the call just runs
  await page.goto(`/#/chat/${bot}`);
  await say(page, "現在幾點");
  await expect(page.locator(".reply .text").last()).toContainText("跑完了");
  await expect(card(page)).toHaveCount(0);
  await svc.stop();
});

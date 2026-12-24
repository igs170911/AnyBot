import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import {
  type Fake,
  fakeService,
  login,
  makeBot,
  SCREENS,
  startServer,
} from "./helpers";

type Ctx = Awaited<ReturnType<Browser["newContext"]>>;

/** A fresh server of its own, so the first three Bots are the ones made here. */
async function start(browser: Browser, name: string) {
  const dir = path.resolve(import.meta.dirname, `../../target/e2e-${name}`);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx, { bot: false });
  return { server, ctx };
}

const NAMES = ["甲", "乙", "丙"];

/** Three Bots, each on its own fake service and with its own model name. */
async function members(
  ctx: Ctx,
  say: (string | undefined)[],
  delays = [0, 0, 0],
  sequences: (string[] | undefined)[] = [],
) {
  const svcs: Fake[] = [];
  const ids: number[] = [];
  for (const [i, n] of NAMES.entries()) {
    const svc = await fakeService({
      say: say[i],
      sequence: sequences[i],
      delay: delays[i] || undefined,
    });
    svcs.push(svc);
    ids.push(await makeBot(ctx, n, [svc], `model-${n}`));
  }
  return { svcs, ids };
}

async function newGroupChat(page: Page) {
  await page.goto("/#/");
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  await rail.getByRole("button", { name: "新增" }).click();
  await page.getByRole("menuitem", { name: "群組聊天" }).click();
  // the 新增 dialog: tick the three Bots, then open the group's settings
  const dlg = page.getByRole("dialog", { name: "新增" });
  for (const n of NAMES)
    await dlg.getByRole("checkbox", { name: n, exact: true }).click();
  await dlg.getByRole("button", { name: /開始聊天/ }).click();
  // wait for the chat to settle on its conversation: a late redirect would undo the goto below
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
  const id = /#\/chat\/(\d+)/.exec(page.url())?.[1];
  await page.goto(`/#/manage/bot/${id}`);
  await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
  return rail;
}

/** Three Bots on the real husky model (no scripted answers). */
async function realMembers(ctx: Ctx) {
  const ids: number[] = [];
  for (const n of NAMES) ids.push(await makeBot(ctx, n, ["husky"]));
  return ids;
}

const names = (page: Page) => page.locator(".speaker b");

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

async function openGroup(page: Page, name = "群組聊天") {
  await page.goto("/#/");
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  await rail.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

// FR-bot-28
test("create_from_plus_menu_tick_and_order_members_then_chat", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser, "group-main");
  const { svcs, ids } = await members(
    ctx,
    ["我是甲", "我是乙", "我是丙"],
    [0, 1500, 0],
  );
  const page = await ctx.newPage();
  try {
    await newGroupChat(page);
    // made from the dialog with the three Bots ticked; then its settings page
    const rows = page.locator(".member-row");
    await expect(rows).toHaveText(["甲", "乙", "丙"]);
    for (const n of NAMES)
      await expect(page.getByRole("switch", { name: n })).toBeChecked();
    // untick and tick again: the member goes last; the choice is saved
    await page.getByRole("switch", { name: "甲" }).click();
    await expect(rows).toHaveText(["乙", "丙", "甲"]);
    await page.getByRole("switch", { name: "甲" }).click();
    await expect(rows).toHaveText(["乙", "丙", "甲"]);
    // drag 甲 in front of 乙
    await rows.filter({ hasText: "甲" }).dragTo(rows.filter({ hasText: "乙" }));
    await expect(rows).toHaveText(["甲", "乙", "丙"]);
    await page.reload();
    await expect(rows).toHaveText(["甲", "乙", "丙"]);

    // the group is in the rail with its three members' faces stacked
    await openGroup(page);
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await expect(rail.locator(".face-stack").first()).toBeVisible();
    await expect(page.getByLabel("訊息")).toHaveAttribute(
      "placeholder",
      "傳訊息給 群組聊天",
    );
    // the composer's plus names the members and leads to the settings
    await page.getByRole("button", { name: "更多" }).click();
    await expect(page.getByRole("menuitem")).toHaveText("成員：甲、乙、丙");
    await page.getByRole("menuitem").click();
    await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
    await openGroup(page);

    await say(page, "大家好");
    // 乙 is slow: the status bar names who is answering and where in the round
    await expect(page.locator(".mood")).toContainText("乙 正在回答（2/3）");
    // one face of the answering member above the input, never the stack
    await expect(page.locator(".mood svg")).toHaveCount(1);
    await expect(page.locator(".mood .face-stack")).toHaveCount(0);
    // the rail's stack puts that member in front
    await expect(rail.locator(".face-stack").first()).toHaveAttribute(
      "data-front",
      String(ids[1]),
    );
    await expect(page.locator(".reply .text")).toHaveText([
      "我是甲",
      "我是乙",
      "我是丙",
    ]);
    await expect(names(page)).toHaveText(["甲", "乙", "丙"]);
    await expect(page.locator(".mood")).not.toContainText("正在回答");
    // each member called its own model
    expect(svcs.map((s) => s.models)).toEqual([
      ["model-甲"],
      ["model-乙"],
      ["model-丙"],
    ]);
  } finally {
    await page.close();
    await server.stop();
    await Promise.all(svcs.map((s) => s.stop()));
  }
});

test("a_reply_naming_a_member_hands_over_and_the_screenshot", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser, "group-handoff");
  await realMembers(ctx);
  const page = await ctx.newPage();
  try {
    const g = await ctx.request.post("/api/bots", { data: { kind: "group" } });
    expect(g.ok()).toBeTruthy();
    await page.goto("/#/");
    await openGroup(page);
    // only 甲 is named: 甲 answers, 乙 is skipped, 丙 gets the hand-off
    await say(
      page,
      "@甲 你先用一句話回應，然後在最後一行單獨寫「@丙 請你補充一句」，不要寫別的",
    );
    // 甲 answers and names 丙, who gets the hand-off; 乙 was not named
    await expect(names(page)).toHaveText(["甲", "丙"], { timeout: 90_000 });
    await expect(page.locator(".reply .text")).toHaveCount(2);
    await expect(page.locator(".mood")).not.toContainText("正在回答", {
      timeout: 60_000,
    });
    await page.screenshot({ path: `${SCREENS}/group.png` });
  } finally {
    await page.close();
    await server.stop();
  }
});

test("regenerate_redoes_only_the_last_member", async ({ browser }) => {
  const { server, ctx } = await start(browser, "group-regen");
  await realMembers(ctx);
  const page = await ctx.newPage();
  try {
    const g = await ctx.request.post("/api/bots", { data: { kind: "group" } });
    expect(g.ok()).toBeTruthy();
    await openGroup(page);
    await say(page, "@甲 @乙 @丙 請各用一句話打招呼，不要 @ 任何人");
    const text = page.locator(".reply .text");
    await expect(text).toHaveCount(3, { timeout: 90_000 });
    await expect(page.locator(".mood")).not.toContainText("正在回答", {
      timeout: 60_000,
    });
    const before = await text.allTextContents();
    await page
      .locator(".msg-row:not(.user)")
      .last()
      .locator(".msg-more")
      .click();
    await page.getByRole("menuitem", { name: "重新產生" }).click();
    // only the last member answers again; the others stay
    await expect(page.locator(".versions")).toHaveText("2/2", {
      timeout: 60_000,
    });
    await expect(text).toHaveCount(3);
    await expect(page.locator(".mood")).not.toContainText("正在回答", {
      timeout: 60_000,
    });
    const after = await text.allTextContents();
    expect(after.slice(0, 2)).toEqual(before.slice(0, 2));
    await expect(names(page)).toHaveText(["甲", "乙", "丙"]);
    await page.screenshot({ path: `${SCREENS}/group-regenerate.png` });
  } finally {
    await page.close();
    await server.stop();
  }
});

test("the_at_menu_picks_a_member", async ({ browser }) => {
  const { server, ctx } = await start(browser, "group-at");
  await realMembers(ctx);
  const page = await ctx.newPage();
  try {
    await ctx.request.post("/api/bots", { data: { kind: "group" } });
    await page.goto("/#/");
    await openGroup(page);
    const box = page.getByLabel("訊息");
    await box.fill("@");
    const list = page.getByRole("list", { name: "成員" });
    await expect(list.getByRole("button")).toHaveText(["甲", "乙", "丙"]);
    await box.fill("@丙");
    await expect(list.getByRole("button")).toHaveText(["丙"]);
    await box.fill("@");
    await box.press("ArrowDown");
    await box.press("Enter");
    await expect(box).toHaveValue("@乙 ");
    await box.pressSequentially("你看，請用一句話回");
    await box.press("Enter");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await expect(page.locator(".reply .text")).toHaveCount(1);
    await expect(names(page)).toHaveText(["乙"]);
  } finally {
    await page.close();
    await server.stop();
  }
});

test("a_group_needs_two_bots", async ({ browser }) => {
  const { server, ctx } = await start(browser, "group-few");
  const page = await ctx.newPage();
  try {
    await makeBot(ctx, "甲", ["husky"]);
    await page.goto("/#/");
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "新增" }).click();
    await page.getByRole("menuitem", { name: "群組聊天" }).click();
    const dlg = page.getByRole("dialog", { name: "新增" });
    await dlg.getByRole("checkbox", { name: "甲", exact: true }).click();
    await expect(dlg.getByRole("button", { name: /開始聊天/ })).toBeDisabled();
    await expect(dlg.getByText("至少選兩個 Bot")).toBeVisible();
    // no conversation was made: still where a device that has opened no Bot starts
    await expect(page).toHaveURL(/#\/now$/);
  } finally {
    await page.close();
    await server.stop();
  }
});

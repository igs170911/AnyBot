import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

/** The five cut-off cases the user named, after the fix, and the option-A rail on a phone. */

const EDGE = 12;

/** Bots a test made for itself; removed after it so later specs see a short rail. */
const made: number[] = [];
test.afterEach(async ({ context }) => {
  for (const id of made.splice(0))
    await context.request.delete(`/api/bots/${id}`);
});

/** `slow` puts the Bot on a fake service that holds its answer back (the only way to keep it answering); otherwise it is on the real husky. */
async function setup(
  context: Parameters<typeof login>[0],
  tag: string,
  slow = false,
) {
  const svc = slow ? await fakeService({ pause: 6000 }) : undefined;
  await login(context);
  const main = await makeBot(context, `主角${tag}`, [svc ?? "husky"]);
  made.push(main);
  await context.request.put(`/api/bots/${main}`, { data: { pinned: false } });
  for (let i = 1; i <= 16; i++) {
    const r = await context.request.post("/api/bots", {
      data: { name: `夥伴${tag}${String(i).padStart(2, "0")}` },
    });
    const { id } = (await r.json()) as { id: number };
    made.push(id);
    if (i <= 2)
      await context.request.put(`/api/bots/${id}`, { data: { pinned: true } });
  }
  return { svc, main };
}

test("rail_list_ends_above_the_bottom_bar", async ({ page, context }) => {
  const { svc, main } = await setup(context, "甲");
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${main}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    const scroll = rail.locator(".rail-scroll");
    await scroll.evaluate((el) => {
      el.scrollTop = el.scrollHeight;
    });
    const last = await rail.locator(".bot-row").last().boundingBox();
    const area = await scroll.boundingBox();
    const foot = await rail.locator(".rail-foot").boundingBox();
    if (!last || !area || !foot) throw new Error("rail not measured");
    expect(foot.y - (last.y + last.height)).toBeGreaterThanOrEqual(EDGE);
    expect(
      area.y + area.height - (last.y + last.height),
    ).toBeGreaterThanOrEqual(EDGE);
    await page.screenshot({ path: `${SCREENS}/fix-rail-bottom.png` });
  } finally {
    await svc?.stop();
  }
});

test("search_panel_is_not_clipped", async ({ page, context }) => {
  const { svc, main } = await setup(context, "乙");
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${main}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page
      .getByLabel("訊息")
      .fill("這是一句比較長的話，用來看搜尋面板會不會把字切掉。請用一句話回");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    await rail.getByRole("button", { name: "搜尋", exact: true }).click();
    await page.getByLabel("搜尋對話").fill("搜尋面板");
    // (the model's answer may repeat the words: look at my message's hit)
    const hit = page
      .locator(".search-results .hit", { hasText: "比較長的話" })
      .first();
    await expect(hit).toBeVisible();
    const panel = page.locator(".search-panel");
    const p = await panel.boundingBox();
    const h = await hit.boundingBox();
    if (!p || !h) throw new Error("panel not measured");
    expect(p.x).toBeGreaterThanOrEqual(EDGE);
    expect(h.x + h.width).toBeLessThanOrEqual(p.x + p.width);
    const clipped = await hit.evaluate((el) => el.scrollWidth > el.clientWidth);
    expect(clipped).toBe(false);
    await page.screenshot({ path: `${SCREENS}/fix-search.png` });
  } finally {
    await svc?.stop();
  }
});

test("send_menu_leaves_the_queued_line_alone", async ({ page, context }) => {
  const { svc, main } = await setup(context, "丙", true);
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${main}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const say = async (t: string) => {
      await page.getByLabel("訊息").fill(t);
      await page.getByLabel("訊息").press("Enter");
    };
    await say("慢慢說");
    await expect(page.locator(".reply .text")).toHaveText("第一段");
    await page.getByLabel("訊息").fill("排隊的話");
    await page.getByLabel("訊息").press("Control+Enter");
    await expect(page.locator("p.queued")).toBeVisible();
    await page.getByLabel("訊息").fill("馬上改");
    await page.getByRole("button", { name: "更多送法" }).click();
    const pop = page.getByRole("menuitem", { name: "做完這輪再說" });
    await expect(pop).toBeVisible();
    const m = await page.locator(".send-pop").boundingBox();
    const q = await page.locator("p.queued").boundingBox();
    if (!m || !q) throw new Error("menu not measured");
    expect(m.y).toBeGreaterThanOrEqual(q.y + q.height);
    await expect(page.getByRole("button", { name: "取消" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/fix-send-menu.png` });
  } finally {
    await svc?.stop();
  }
});

test("model_picker_stays_off_the_window_edge", async ({ page, context }) => {
  const { svc, main } = await setup(context, "丁");
  try {
    // a shorter window, so the list has to flip above the button
    await page.setViewportSize({ width: 1440, height: 640 });
    await page.goto(`/#/manage/bot/${main}`);
    await page.getByRole("button", { name: "主要模型" }).click();
    const pop = page.locator(".pop");
    await expect(pop).toBeVisible();
    const b = await pop.boundingBox();
    if (!b) throw new Error("picker not measured");
    expect(b.y + b.height).toBeLessThanOrEqual(640 - EDGE);
    expect(b.x + b.width).toBeLessThanOrEqual(1440 - EDGE);
    await page.screenshot({ path: `${SCREENS}/fix-model-picker.png` });
  } finally {
    await svc?.stop();
  }
});

test("new_bot_button_sits_with_the_title", async ({ page, context }) => {
  const { svc } = await setup(context, "戊");
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/manage/bot");
    const add = page.getByRole("button", { name: "新 Bot" });
    await expect(add).toBeVisible();
    // both boxes in one go: a bar above the page may appear while measuring
    const { b, h1 } = await page.evaluate(() => {
      const rect = (e: Element | null) => {
        const r = e?.getBoundingClientRect();
        return {
          x: r?.x ?? 0,
          y: r?.y ?? 0,
          width: r?.width ?? 0,
          height: r?.height ?? 0,
        };
      };
      const button = [...document.querySelectorAll("button")].find((x) =>
        x.textContent?.includes("新 Bot"),
      );
      return {
        b: rect(button ?? null),
        h1: rect(document.querySelector(".pg-head h1")),
      };
    });
    expect(b.y).toBeGreaterThanOrEqual(EDGE);
    expect(1440 - (b.x + b.width)).toBeGreaterThanOrEqual(EDGE * 2);
    expect(Math.abs(b.y + b.height / 2 - (h1.y + h1.height / 2))).toBeLessThan(
      24,
    );
    await page.screenshot({ path: `${SCREENS}/fix-new-bot-button.png` });
  } finally {
    await svc?.stop();
  }
});

test("rail_a_on_a_phone_opens_a_sheet", async ({ page, context }) => {
  const { svc, main } = await setup(context, "己");
  try {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/chat/${main}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page.getByLabel("訊息").fill("你好，請用一句話回");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await page.locator(".top .ts-btn").click();
    const sheet = page.getByRole("dialog", { name: "切換對話" });
    await expect(sheet).toBeVisible();
    await expect(page.locator(".ts-sheet")).toHaveCount(1);
    await expect(page.locator(".ts-pop")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/rail-a-phone.png` });
    // Esc closes it and leaves the title button focused
    await page.keyboard.press("Escape");
    await expect(sheet).toHaveCount(0);
  } finally {
    await svc?.stop();
  }
});

test("switcher_keys_and_new_thread_shortcut", async ({ page, context }) => {
  const { svc, main } = await setup(context, "辛");
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${main}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const first = page.url();
    // Ctrl+N starts a new conversation
    await page.keyboard.press("Control+n");
    await expect(page).not.toHaveURL(first);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    // ↓ ↓ ↵ in the switcher opens the second row (the older conversation)
    await page.locator(".top .ts-btn").click();
    const box = page.getByRole("dialog", { name: "切換對話" });
    await expect(box.locator(".thread-row")).toHaveCount(2);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await expect(box.locator(".thread-row.kb")).toHaveCount(1);
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(first);
    await expect(box).toHaveCount(0);
  } finally {
    await svc?.stop();
  }
});

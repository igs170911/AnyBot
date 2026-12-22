import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/**
 * Search by meaning and the memory map (#137): the built-in model comes in on
 * first use (the real one, from Hugging Face), the test bench shows each step,
 * a note lists the notes close in meaning, and the map lights up what a reply
 * used and what a search finds. Screenshots at 1440×900 and 390×844.
 */

const DIR = path.join(SCREENS, "memory-map");

const NOTES: [string, string, string][] = [
  [
    "王小明",
    "person",
    "大學同學，在台積電做製程工程師。手機 0912-345-678，LINE 用 xiaoming_w。",
  ],
  [
    "阿傑",
    "person",
    "一起打籃球的朋友，做室內設計。每週四晚上在南港運動中心打球。",
  ],
  [
    "新家裝潢",
    "project",
    "南港的新房子，總預算 120 萬，廚房 35 萬。設計圖定稿，木工 12 月開始。見 [[阿傑]]",
  ],
  [
    "日本旅行 2027",
    "project",
    "四月去京都、大阪賞櫻。機票訂了華航，4 月 3 日出發。",
  ],
  ["咖啡", "topic", "早上喝手沖，淺焙衣索比亞豆，水溫 92 度。"],
  ["貓咪麻糬", "topic", "家裡的橘貓，每年 10 月打疫苗，在內湖的安心動物醫院。"],
  [
    "2026-12-01 日誌",
    "journal",
    "早上帶麻糬去打疫苗，下午寫財報簡報，晚上和 [[阿傑]] 打球。",
  ],
];

test("search by meaning, the test bench, close notes and the memory map", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = (await (
    await context.request.post("/api/bots", {
      data: { name: "小記", kind: "bot" },
    })
  ).json()) as { id: number };
  const ids: number[] = [];
  try {
    for (const [title, kind, body] of NOTES) {
      const r = await context.request.post("/api/memory", {
        data: { title, kind, body, bot: bot.id },
      });
      expect(r.ok()).toBeTruthy();
      ids.push(((await r.json()) as { id: number }).id);
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/memory/bot/${bot.id}`);
    // the model is fetched once there are notes, then every chunk gets a vector
    await expect(page.getByText(/^\d+ 篇$/)).toBeVisible({ timeout: 240_000 });
    await page.screenshot({ path: `${DIR}/list-1440.png` });

    // the test bench: a question that shares no words with the note
    await page.getByText("進階", { exact: true }).click();
    await page
      .getByLabel("輸入一句話，看會找到哪些段落")
      .fill("我老同學的電話幾號");
    await page.getByRole("button", { name: "找找看" }).click();
    const first = page.locator("[data-probe] ~ .mem-list .ui-list-row").first();
    await expect(first).toContainText("王小明");
    await expect(first).toContainText("意思排第");
    await expect(first).toContainText("會帶上");
    await page
      .locator("[data-probe] ~ .mem-list .ui-list-row")
      .last()
      .scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${DIR}/probe-1440.png` });

    // a note: the notes close in meaning
    await page.goto(`/#/memory/${ids[5]}`);
    await expect(page.getByRole("heading", { name: "意思相近" })).toBeVisible();
    await page
      .getByRole("heading", { name: "意思相近" })
      .scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${DIR}/similar-1440.png` });

    // the map, from the memory page, with what a reply used lit up (FR-mem-30)
    await page.goto(`/#/memory/bot/${bot.id}`);
    await page.getByRole("button", { name: "記憶地圖" }).click();
    await expect(page.getByRole("heading", { name: "記憶地圖" })).toBeVisible();
    await page.goto(`/#/memory/map/${ids[0]},${ids[1]}`);
    const canvas = page.locator("canvas.mem-map-canvas");
    await expect(canvas).toBeVisible();
    // every note but the journal, which waits until it is asked for
    expect(
      Number(await canvas.getAttribute("data-points")),
    ).toBeGreaterThanOrEqual(NOTES.length - 1);
    await expect(canvas).toHaveAttribute("data-lit", "2");
    await expect(page.getByText("亮起 2 篇")).toBeVisible();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${DIR}/map-lit-1440.png` });
    await page.getByRole("button", { name: "關閉" }).click();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${DIR}/map-1440.png` });

    // a light swipe of the wheel zooms a little, not to the end
    const zoom = async () => Number(await canvas.getAttribute("data-zoom"));
    const whole = await zoom();
    const box = await canvas.boundingBox();
    if (!box) throw new Error("no map");
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let i = 0; i < 20; i++) await page.mouse.wheel(0, -4);
    await expect.poll(zoom).toBeGreaterThan(whole);
    expect(await zoom()).toBeLessThan(whole * 1.4);
    await page.getByRole("button", { name: "符合畫面" }).click();
    await expect.poll(zoom).toBe(whole);

    // a search lists its notes; one pressed is read beside the map
    await page.getByLabel("在地圖上找").fill("貓咪打疫苗");
    await expect(page.getByText(/亮起 [3-9] 篇/)).toBeVisible();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${DIR}/map-search-1440.png` });
    const panel = page.locator(".mem-map-side");
    await panel.getByRole("button", { name: /貓咪麻糬/ }).click();
    await expect(panel.getByText(/家裡的橘貓/)).toBeVisible();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${DIR}/map-note-1440.png` });
    await panel.getByRole("button", { name: "打開筆記" }).click();
    await expect(page).toHaveURL(new RegExp(`#/memory/${ids[5]}$`));

    // left and opened again: the same note, the same place
    await page.goto("/#/memory/map");
    await expect(canvas).toBeVisible();
    const kept = await zoom();
    await page.getByRole("button", { name: "放大" }).click();
    await expect.poll(zoom).toBeGreaterThan(kept);
    await page.waitForTimeout(400);
    const left = await zoom();
    await page.goto("/#/memory");
    await expect(canvas).toHaveCount(0);
    await page.goto("/#/memory/map");
    await expect.poll(zoom).toBe(left);
    await page.getByRole("button", { name: "顯示設定" }).click();
    await page.screenshot({ path: `${DIR}/map-settings-1440.png` });
    await page.keyboard.press("Escape");

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/memory/map/${ids[0]}`);
    await expect(canvas).toBeVisible();
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${DIR}/map-390.png` });
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth,
    );
    expect(wide).toBeLessThanOrEqual(390);
    await page.goto(`/#/memory/bot/${bot.id}`);
    await expect(page.getByText(/^\d+ 篇$/)).toBeVisible();
    await page.screenshot({ path: `${DIR}/list-390.png` });
  } finally {
    for (const id of ids)
      await context.request.post(`/api/memory/${id}/delete`);
    await context.request.delete(`/api/bots/${bot.id}`);
  }
});

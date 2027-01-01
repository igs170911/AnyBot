import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-polish-data");
const SIZE = { width: 1440, height: 900 };

const RICH = `## 三種語言比較

先看結論：**想快速上手選 Python**，要效能與安全選 Rust，部署簡單選 Go[^1]。

| 語言 | 年份 | 速度 | GitHub 星數 | 適合 |
|---|---|---|---|---|
| Python | 1991 | 中 | 62,400 | 資料、腳本、AI |
| Rust | 2015 | 快 | 98,100 | 系統、伺服器 |
| Go | 2009 | 快 | 121,300 | 雲端服務 |

> [!TIP]
> 三者都能寫伺服器，差別在**團隊上手成本**：先挑一個做出原型再說。

![示意圖：山形起伏代表學習曲線](/mock-pic.svg)

\`\`\`python
def greet(name):
    return f"hello {name}"
\`\`\`

[^1]: 星數為示意數字。`;

const PIC = `<svg xmlns="http://www.w3.org/2000/svg" width="290" height="136"><rect width="290" height="136" fill="#f0d9c0"/><circle cx="225" cy="42" r="19" fill="#e8a37a"/><path d="M0 136 L0 100 L70 40 L120 90 L180 50 L290 110 L290 136Z" fill="#b8967a"/></svg>`;

type Seed = { bot: number; thread: number; rich: number; provider: number };

/** A conversation written straight into the event log, with real times. */
function seed(s: Seed) {
  const db = new DatabaseSync(`${DIR}/anybot.db`);
  const at = (h: number, mi: number, daysAgo: number) => {
    const d = new Date();
    d.setDate(d.getDate() - daysAgo);
    d.setHours(h, mi, 0, 0);
    return d.getTime();
  };
  const add = (
    thread: number,
    ms: number,
    kind: string,
    body: object,
    turn: number | null = null,
  ) =>
    Number(
      db
        .prepare(
          "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, kind, actor, body, v) VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
        )
        .run(
          ms,
          s.bot,
          thread,
          turn,
          kind,
          kind === "chat.user" ? "user" : "bot",
          JSON.stringify(body),
        ).lastInsertRowid,
    );
  const answer = (thread: number, turn: number, ms: number, text: string) => {
    const start = add(
      thread,
      ms,
      "turn.started",
      { provider_id: s.provider, model: "sonnet" },
      turn,
    );
    add(thread, ms + 1, "text.done", { text, interrupted: false }, turn);
    const end = add(
      thread,
      ms + 2,
      "turn.ended",
      {
        reason: "done",
        duration_ms: 2100,
        usage: { input: 200, output: 112 },
        model: "sonnet",
      },
      turn,
    );
    return { start, end };
  };
  const t = s.thread;
  const yesterday = at(18, 12, 1);
  add(t, yesterday, "chat.user", {
    text: "冰箱只有雞蛋、番茄跟一點吐司，晚餐怎麼辦？",
  });
  const a1 = answer(
    t,
    1,
    yesterday + 5000,
    "有這三樣就很夠了，做個**番茄炒蛋吐司**：番茄先炒出汁，蛋液半熟就起鍋，吐司烤到微焦再疊上去。",
  );
  add(t, yesterday + 8000, "chat.reaction", {
    target_seq: a1.start,
    emoji: "👍",
    on: true,
  });
  add(t, yesterday + 60_000, "chat.user", {
    text: "好，那吐司要用烤箱還是平底鍋？",
  });
  const a2 = answer(
    t,
    2,
    yesterday + 65_000,
    "平底鍋就好，小火不放油，兩面各煎一分鐘，比烤箱快又不容易焦。",
  );
  const today = Math.min(at(9, 50, 0), Date.now() - 4 * 3600_000);
  add(t, today, "chat.user", { text: "昨天那個做好了，超好吃" });
  answer(
    t,
    3,
    today + 4000,
    "另外，如果有洋蔥，切一點絲跟番茄一起炒，會更有甜味。",
  );
  answer(
    t,
    4,
    today + 9000,
    "要不要我順便把步驟整理成一張清單，你煮的時候照著做？",
  );
  // this device has read up to the end of the second answer
  const dev = db
    .prepare("SELECT id FROM devices WHERE revoked_ms IS NULL LIMIT 1")
    .get() as { id: string };
  db.prepare(
    "INSERT OR REPLACE INTO thread_reads (device_id, thread_id, last_read_seq) VALUES (?, ?, ?)",
  ).run(dev.id, t, a2.end);
  add(s.rich, today, "chat.user", { text: "幫我比較三種語言，再附一張示意圖" });
  answer(s.rich, 1, today + 3000, RICH);
  db.close();
}

async function open(ctx: BrowserContext, bot: number, thread: number) {
  const page = await ctx.newPage();
  await page.setViewportSize(SIZE);
  await page.route("**/mock-pic.svg", (r) =>
    r.fulfill({ contentType: "image/svg+xml", body: PIC }),
  );
  await page.goto(`/#/chat/${bot}/${thread}`);
  await expect(page.locator(".msg-row:not(.user)").first()).toBeVisible();
  return page;
}

const shot = async (page: Page, name: string) => {
  await page.waitForTimeout(450); // rows finish fading in
  await page.screenshot({ path: `${SCREENS}/p238-${name}.png` });
};

// FR-chat-31, FR-chat-32, FR-chat-33
test("chat_polish_states", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const svc = await fakeService({ say: "好的，來看看", delay: 2500 });
  let server = await startServer(DIR);
  let ctx = await browser.newContext({ baseURL: server.url, viewport: SIZE });
  let s: Seed;
  try {
    await login(ctx);
    const bot = await makeBot(ctx, "聊天甲", [svc]);
    await ctx.request.put(`/api/bots/${bot}`, {
      data: { face: { shape: "gem", accessory: null, color: "#7fd8cf" } },
    });
    const provider = (
      (await (await ctx.request.get("/api/providers")).json()) as {
        providers: { id: number; name: string }[];
      }
    ).providers.find((p) => p.name.startsWith("聊天甲"))?.id;
    const thread = (
      (await (await ctx.request.get(`/api/bots/${bot}/thread`)).json()) as {
        id: number;
      }
    ).id;
    const rich = (
      (await (
        await ctx.request.post(`/api/bots/${bot}/threads`, { data: {} })
      ).json()) as { id: number }
    ).id;
    s = { bot, thread, rich, provider: provider ?? 0 };
    // the same device comes back, so its read mark is the one seeded below
    const state = await ctx.storageState();
    await ctx.close();
    await server.stop();
    seed(s);
    server = await startServer(DIR);
    ctx = await browser.newContext({
      baseURL: server.url,
      viewport: SIZE,
      storageState: state,
    });

    // default: time lines, the unread line (opening scrolls to it), a reaction
    const page = await open(ctx, s.bot, s.thread);
    await expect(page.locator(".stamp")).toHaveCount(2);
    // on January 1 yesterday is in another year: the line says the year instead of the weekday
    const now = new Date();
    const lastYear = now.getMonth() === 0 && now.getDate() === 1;
    await expect(page.locator(".stamp").first()).toContainText(
      lastYear
        ? /\d+年12月31日 [上下]午\d+:\d\d/
        : /\d+月\d+日週. [上下]午\d+:\d\d/,
    );
    await expect(page.locator(".unread-line")).toHaveText("以下為未讀");
    await expect(page.locator(".react.mine")).toHaveText("👍1");
    await expect(page.locator(".reply .meta")).toHaveCount(0);
    await expect(page.locator(".chat-scroll")).not.toContainText("token");
    await expect(page.locator(".unread-line")).toBeInViewport();
    // the face above the box is small
    const face = await page.locator(".mood svg").boundingBox();
    expect(face?.width).toBeLessThanOrEqual(40);
    await page.evaluate(() => {
      const el = document.querySelector(".chat-scroll");
      if (el) el.scrollTop = 0;
    });
    await shot(page, "default");

    // hover: the three actions, the exact time and the reaction picker
    const first = page.locator(".msg-row:not(.user)").first();
    await first.hover();
    await first.getByRole("button", { name: "新增表情回應" }).click();
    await expect(page.locator(".react-grid button")).toHaveCount(24);
    const pop = await page.locator(".react-pop").boundingBox();
    const col = await page.locator(".chat-col").first().boundingBox();
    expect((pop?.x ?? 0) + (pop?.width ?? 0)).toBeLessThanOrEqual(
      (col?.x ?? 0) + (col?.width ?? 0) + 1,
    );
    await shot(page, "hover");
    // react live: a second device sees it without reloading
    const other = await open(ctx, s.bot, s.thread);
    await page.getByRole("button", { name: "🎉" }).click();
    // while it pops in, the new pill already sits in the row (it once flashed full-width below)
    await page.locator(".react.fresh").waitFor();
    const born = await page.locator(".react.fresh").boundingBox();
    const row = await page.locator(".reacts").first().boundingBox();
    expect(born?.width ?? 999).toBeLessThan(90);
    const mid = (b: typeof born) => (b?.y ?? 0) + (b?.height ?? 0) / 2;
    expect(Math.abs(mid(born) - mid(row))).toBeLessThan(4);
    await expect(other.locator(".react.mine")).toHaveText(["👍1", "🎉1"]);
    await other.close();
    await page.getByRole("button", { name: "移除回應 🎉" }).click();
    await expect(page.locator(".react.mine")).toHaveCount(1);
    // the ＋ pill beside the reactions opens the picker right there
    await first.hover();
    await first.getByRole("button", { name: "再加一個表情回應" }).click();
    await expect(first.locator(".reacts .react-pop")).toBeVisible();
    await shot(page, "react-add");
    await first
      .locator(".reacts .react-quick")
      .getByRole("button", { name: "🙏" })
      .click();
    await expect(page.locator(".react.mine")).toHaveText(["👍1", "🙏1"]);
    await page.getByRole("button", { name: "移除回應 🙏" }).click();
    await expect(page.locator(".react.mine")).toHaveCount(1);

    // ⋯ menu with the model line as the last grey line
    await first.hover();
    await first.getByRole("button", { name: "更多選項" }).click();
    const menu = page.locator(".msg-pop");
    await expect(menu.locator(".msg-info")).toContainText(
      "聊天甲服務0 · sonnet · 2.1 秒 · 312 token",
    );
    await expect(menu.getByRole("menuitem", { name: /還原/ })).toHaveCount(0);
    const mb = await menu.boundingBox();
    expect((mb?.x ?? 0) + (mb?.width ?? 0)).toBeLessThanOrEqual(SIZE.width);
    await shot(page, "menu");
    await page.close();

    // rich answer
    const rp = await open(ctx, s.bot, s.rich);
    await expect(rp.locator(".md-table")).toBeVisible();
    await expect(rp.locator(".markdown-alert-tip")).toBeVisible();
    await expect(rp.locator(".md-cap")).toContainText("示意圖");
    await rp.locator("th .md-sort").nth(3).click();
    await expect(
      rp.locator("tbody tr").first().locator("td").first(),
    ).toHaveText("Python");
    await rp.locator("th .md-sort").nth(3).click();
    await expect(
      rp.locator("tbody tr").first().locator("td").first(),
    ).toHaveText("Go");
    await rp.locator("th .md-sort").nth(1).click();
    await rp.mouse.move(5, 5);
    await rp.evaluate(() => {
      const el = document.querySelector(".chat-scroll");
      if (el) el.scrollTop = 0;
    });
    await shot(rp, "rich");

    // dark mode
    await rp.emulateMedia({ colorScheme: "dark" });
    await rp.close();
    const dark = await open(ctx, s.bot, s.thread);
    await dark.emulateMedia({ colorScheme: "dark" });
    await expect(dark.locator("html")).toHaveAttribute("data-theme", "dark");
    await dark.evaluate(() => {
      const el = document.querySelector(".chat-scroll");
      if (el) el.scrollTop = 0;
    });
    await shot(dark, "dark");
    await dark.close();

    // working: the shimmer phrase rotates and the face stays small
    const work = await open(ctx, s.bot, s.thread);
    const box = work.getByLabel("訊息");
    await box.fill("再多說一點");
    await box.press("Enter");
    await expect(work.locator(".mood .shimmer")).toBeVisible();
    await shot(work, "working");
  } finally {
    await ctx.close().catch(() => {});
    await server.stop();
    await svc.stop();
  }
});

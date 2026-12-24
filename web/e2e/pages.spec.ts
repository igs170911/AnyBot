import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import {
  fakeService,
  login,
  makeBot,
  PASSWORD,
  SCREENS,
  startServer,
} from "./helpers";
import { loopBot, loopService } from "./loopHelpers";
import { shootAll, writeOverviews } from "./pagesShots";

/** Every route, in light and dark at desktop width and light at phone width (docs/UI.md 第十一節). */
const ROUTES: { name: string; hash: string }[] = [
  { name: "chat", hash: "/" },
  { name: "now", hash: "/now" },
  { name: "more", hash: "/more" },
  { name: "memory", hash: "/memory" },
  { name: "files", hash: "/outputs" },
  { name: "schedule", hash: "/schedule" },
  { name: "automation", hash: "/automation" },
  { name: "tasks", hash: "/activity" },
  { name: "usage", hash: "/usage" },
  { name: "manage-bots", hash: "/manage/bot" },
  { name: "manage-bot", hash: "/manage/bot/default" },
  { name: "manage-bot-rules", hash: "/manage/bot/default/rules" },
  { name: "manage-bot-more", hash: "/manage/bot/default/more" },
  { name: "manage-models", hash: "/manage/models" },
  { name: "manage-skills", hash: "/manage/skills" },
  { name: "manage-skills-add", hash: "/manage/skills/add" },
  { name: "manage-machines", hash: "/manage/machines" },
  { name: "manage-security", hash: "/manage/security" },
  { name: "manage-security-rules", hash: "/manage/security/rules" },
  { name: "manage-security-browser", hash: "/manage/security/browser" },
  { name: "manage-system", hash: "/manage/system" },
  { name: "faces", hash: "/faces" },
  { name: "design", hash: "/design" },
];

const SIZES = [
  { tag: "1440", width: 1440, height: 900 },
  { tag: "390", width: 390, height: 844 },
];

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

const RICH = `## 比較結果

先看結論：

- Python：好上手
- Rust：安全又快

| 語言 | 年份 |
|---|---|
| Python | 1991 |
| Rust | 2015 |

\`\`\`python
def greet(name):
    return f"hello {name}"
\`\`\`

速度大約是 $t = \\frac{n}{v}$。
`;

test("every_page_in_three_looks", async ({ page, context, browser }) => {
  test.setTimeout(420_000);
  await login(context);
  for (const r of ROUTES)
    await shootAll(page, r.name, () => page.goto(`/#${r.hash}`));

  // the pages that need something in them
  const svc = await loopService((_s, n) =>
    n % 2 === 0
      ? { call: [{ name: "now", args: {} }], say: "我來看看。" }
      : { say: RICH },
  );
  const ask = await loopService((_s, n) =>
    n % 2 === 0
      ? { call: [{ name: "now", args: {} }], say: "我來看看。" }
      : { say: "收到時間了。" },
  );
  const askStops: (() => Promise<void>)[] = [];
  try {
    const bot = await loopBot(context, "展示甲", svc, {
      "bot.permission_mode": "allow_all",
    });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    await say(page, "請整理一下");
    await expect(page.locator(".reply .md h2")).toBeVisible({
      timeout: 20_000,
    });
    await shootAll(page, "chat-reply", () => page.goto(`/#/chat/${bot}`));
    await shootAll(page, "chat-steps", async () => {
      await page.goto(`/#/chat/${bot}`);
      await page.locator(".reply .text").first().hover();
      await page.locator(".msg-row:not(.user) .msg-more").first().click();
      await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
    });
    await shootAll(page, "chat-switcher", async () => {
      // the list is open from the last look: two jumps in a few milliseconds are one to the page, which keeps it open
      await page.goto("/#/faces");
      await expect(page.locator(".top .ts-btn")).toHaveCount(0);
      await page.goto(`/#/chat/${bot}`);
      await page.locator(".top .ts-btn").click();
      await expect(
        page.getByRole("dialog", { name: "切換對話" }),
      ).toBeVisible();
    });
    await shootAll(page, "manage-bot-real", () =>
      page.goto(`/#/manage/bot/${bot}`),
    );

    const ask1 = await loopBot(context, "核准乙", ask, {
      "bot.permission_mode": "ask_all",
    });
    await page.goto(`/#/chat/${ask1}`);
    await say(page, "現在幾點");
    await expect(page.getByRole("region", { name: "權限核准" })).toBeVisible();
    await shootAll(page, "chat-approval", () => page.goto(`/#/chat/${ask1}`));

    const asking = await loopService((_s, n) =>
      n === 0
        ? {
            call: [
              {
                name: "ask_user",
                args: {
                  question: "要部署到哪裡？",
                  choices: ["正式機", "測試機"],
                },
              },
            ],
            say: "部署之前先問一下。",
          }
        : { say: "好。" },
    );
    askStops.push(asking.stop);
    const asker = await loopBot(context, "問題丙", asking);
    await page.goto(`/#/chat/${asker}`);
    await say(page, "幫我部署");
    await expect(
      page.getByRole("region", { name: "問題丙 問你" }),
    ).toBeVisible();
    await shootAll(page, "chat-question", () => page.goto(`/#/chat/${asker}`));

    const mk = async (title: string, body: string) =>
      (await (
        await context.request.post("/api/memory", { data: { title, body } })
      ).json()) as { id: number };
    const note = await mk("王小明", "A 公司負責合約，電話 0988-111-222");
    await context.request.put(`/api/memory/${note.id}`, {
      data: { body: "A 公司負責合約，電話 0912-333-444", pinned: true },
    });
    await shootAll(page, "memory-note", () =>
      page.goto(`/#/memory/${note.id}`),
    );

    const skills = (await (
      await context.request.get("/api/skills")
    ).json()) as {
      skills: { id: number }[];
    };
    const first = skills.skills[0]?.id ?? 0;
    await shootAll(page, "manage-skill", () =>
      page.goto(`/#/manage/skills/${first}`),
    );

    await shootAll(page, "face-editor", async () => {
      // the editor is open from the last look: leave the page to close it
      await page.goto("/#/faces");
      await expect(page.getByRole("dialog", { name: "捏臉" })).toHaveCount(0);
      await page.goto(`/#/manage/bot/${bot}`);
      await page.getByRole("button", { name: "捏臉" }).click();
      await expect(page.getByRole("dialog", { name: "捏臉" })).toBeVisible();
    });
  } finally {
    await svc.stop();
    await ask.stop();
    for (const stop of askStops) await stop();
  }

  // signed out, then a first run on an empty data folder
  await context.clearCookies();
  await shootAll(page, "login", async () => {
    await page.goto("/");
    await page.reload();
    await expect(page.getByLabel("密碼", { exact: true })).toBeVisible();
  });
  await login(context);
  await firstRun(browser);
  await writeOverviews(page);
});

/** A server on an empty data folder: the password step, then the two steps after it. */
async function firstRun(browser: Browser) {
  const dir = path.resolve(import.meta.dirname, "../../target/e2e-pages-setup");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const svc = await fakeService();
  try {
    const ctx = await browser.newContext({ baseURL: server.url });
    const page = await ctx.newPage();
    await shootAll(page, "setup-password", async () => {
      await page.goto("/");
      await expect(
        page.getByRole("heading", { name: "設定密碼" }),
      ).toBeVisible();
    });
    const set = await ctx.request.post("/api/auth/setup", {
      data: { password: PASSWORD },
    });
    expect(set.ok()).toBeTruthy();
    await shootAll(page, "setup-model", async () => {
      await page.goto("/");
      await expect(
        page.getByRole("heading", { name: "接一個模型" }),
      ).toBeVisible();
    });
    const p = await ctx.request.post("/api/providers", {
      data: { name: "起步服務", protocol: "openai", base_url: svc.url },
    });
    expect(p.ok()).toBeTruthy();
    await shootAll(page, "setup-bot", async () => {
      await page.goto("/");
      await page.waitForTimeout(500);
    });
    await ctx.close();
  } finally {
    await svc.stop();
    await server.stop();
  }
}

// docs/UI.md 第十一節: the opened states of the management pages, at both sizes.
test("manage_pages_expanded_states", async ({ page, context }) => {
  test.setTimeout(120_000);
  await login(context);
  const svc = await fakeService();
  try {
    const bot = await makeBot(context, "展開乙", [svc]);
    const dir = path.join(SCREENS, "pages");
    mkdirSync(dir, { recursive: true });
    for (const size of SIZES) {
      await page.setViewportSize({ width: size.width, height: size.height });
      const shot = (n: string) =>
        page.screenshot({
          path: path.join(dir, `manage-${n}-${size.tag}.png`),
        });
      // a Bot: the header's ⋯ menu
      await page.goto(`/#/manage/bot/${bot}`);
      await page.getByRole("button", { name: "更多" }).first().click();
      await expect(page.getByRole("menu")).toBeVisible();
      await shot("bot-menu");
      await page.keyboard.press("Escape");
      // the rules: add dialog with its Select opened
      await page.goto(`/#/manage/bot/${bot}/rules`);
      await page.getByRole("button", { name: "新增規則" }).click();
      const dlg = page.getByRole("dialog", { name: "新增規則" });
      await dlg.getByRole("button", { name: "類別" }).click();
      await expect(page.getByRole("listbox")).toBeVisible();
      await shot("select");
      await page.keyboard.press("Escape");
      await shot("rule-dialog");
      await dlg.getByRole("button", { name: "取消" }).click();
      // a service: the row opens and its ⋯ menu
      await page.goto("/#/manage/models");
      await page.locator(".ui-list-text", { hasText: "展開乙" }).click();
      await shot("service-open");
      await page.getByRole("button", { name: "更多" }).first().click();
      await shot("service-menu");
    }
  } finally {
    await svc.stop();
  }
});

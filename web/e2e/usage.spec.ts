import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-usage-data");

/** The pretend agent program; no real agent CLI is ever started. */
const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);

// FR-prov-24
test("usage_section_shows_allowance_and_this_week", async ({ browser }) => {
  // its own server: the services it adds must not leak to other specs
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const fake = await fakeService();
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(context);
    await agent(context);
    await api(context, fake);
  } finally {
    await context.close();
    await fake.stop();
    await server.stop();
  }
});

async function say(context: BrowserContext, bot: string) {
  const chat = await context.newPage();
  await chat.goto("/#/");
  await chat
    .getByRole("navigation", { name: "側邊欄" })
    .getByRole("link", { name: bot })
    .click();
  const box = chat.getByLabel("訊息");
  await box.fill("嗨");
  // the box only sends once the thread has loaded
  await expect(chat.getByRole("button", { name: "送出" })).toBeEnabled();
  await box.press("Enter");
  await expect(chat.locator(".reply .text")).not.toHaveText("");
  await chat.close();
}

async function agent(context: BrowserContext) {
  const page = await context.newPage();
  await page.goto("/#/manage/models");
  await page.getByRole("button", { name: "加服務" }).click();
  await page.getByLabel("外接 Agent", { exact: true }).check();
  await page.getByRole("button", { name: /^Claude Code/ }).click();
  await page.getByText("進階").click();
  await page.getByLabel("啟動指令").fill(`${FAKE} usage`);
  await page.getByRole("button", { name: "加入並測試" }).click();
  await expect(page.getByRole("button", { name: /Claude Code/ })).toContainText(
    "可以用",
  );
  await page.getByRole("button", { name: "完成" }).click();

  const list = (await (await context.request.get("/api/providers")).json()) as {
    providers: { id: number; name: string }[];
  };
  const claude = list.providers.find((p) => p.name === "Claude Code");
  const bot = (await (
    await context.request.post("/api/bots", { data: { name: "用量甲" } })
  ).json()) as { id: number };
  const put = await context.request.put(`/api/bots/${bot.id}/models`, {
    data: {
      main: {
        provider_id: claude?.id ?? 0,
        model: "default",
        thinking: "auto",
      },
      fallbacks: [],
    },
  });
  expect(put.ok()).toBeTruthy();
  await say(context, "用量甲");
  await expect
    .poll(async () => {
      const u = (await (
        await context.request.get(`/api/providers/${claude?.id}/usage`)
      ).json()) as { week: unknown[] };
      return u.week.length;
    })
    .toBe(1);

  // opening the panel asks the agent at once: nothing was asked before
  const row = page.locator(".ui-list-row", { hasText: "Claude Code" });
  await row.click();
  const panel = page.getByRole("region", { name: "用量" });
  const bars = [
    ["5 小時", "32"],
    ["本週（全部）", "18"],
    ["本週 · Opus", "40"],
    ["本週 · Sonnet", "5"],
  ] as const;
  for (const [name, used] of bars) {
    await expect(panel.getByRole("progressbar", { name })).toHaveAttribute(
      "aria-valuenow",
      used,
    );
  }
  await expect(panel).toContainText("已用 32% · 剩 68%");
  await expect(panel).toContainText("已用 5% · 剩 95%");
  await expect(panel).toContainText(/週.\s\d\d:\d\d 重置|\d\d:\d\d 重置/);
  await expect(panel).toContainText("更新");
  await expect(panel.getByRole("button", { name: "重新整理" })).toBeVisible();
  await expect(panel).toContainText("AnyBot 這週記到的");
  await expect(panel.locator("tbody tr")).toHaveCount(1);
  await expect(row).toContainText("本週 · Opus 40%");
  await shot(page, "usage-agent");
}

async function api(
  context: BrowserContext,
  fake: Awaited<ReturnType<typeof fakeService>>,
) {
  await makeBot(context, "用量乙", [fake]);
  await say(context, "用量乙");
  // the call is logged just after the reply ends
  await expect
    .poll(async () => {
      const all = (await (
        await context.request.get("/api/providers")
      ).json()) as {
        providers: { id: number; name: string }[];
      };
      const id = all.providers.find((p) => p.name === "用量乙服務0")?.id;
      const u = (await (
        await context.request.get(`/api/providers/${id}/usage`)
      ).json()) as { week: unknown[] };
      return u.week.length;
    })
    .toBe(1);
  const page = await context.newPage();
  await page.goto("/#/manage/models");
  const row = page.locator(".ui-list-row", { hasText: "用量乙服務0" });
  await row.click();
  const panel = page.getByRole("region", { name: "用量" });
  await expect(panel).toContainText("這家沒有提供剩餘額度");
  await expect(panel.getByRole("button", { name: "重新整理" })).toHaveCount(0);
  await expect(panel.locator("tbody tr")).toHaveCount(1);
  await expect(panel.locator("tbody tr")).toContainText("m");
  await shot(page, "usage-api");
}

async function shot(page: Page, name: string) {
  await page.screenshot({ path: `${SCREENS}/${name}.png` });
}

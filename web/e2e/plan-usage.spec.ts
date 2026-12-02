import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-plan-data");

/** The pretend agent program; no real agent CLI is ever started. */
const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);

test("plan_usage_shows_on_the_manage_page", async ({ browser }) => {
  // its own server: the Claude Code service it adds must not leak to other specs
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await run(context);
  } finally {
    await context.close();
    await server.stop();
  }
});

async function run(context: BrowserContext) {
  await login(context);
  const page = await context.newPage();
  await page.goto("/#/manage/models");
  await page.getByRole("button", { name: "加服務" }).click();
  await page.getByLabel("外接 Agent", { exact: true }).check();
  await page.getByRole("button", { name: /^Claude Code/ }).click();
  await page.getByText("進階").click();
  await page.getByLabel("啟動指令").fill(`${FAKE} plan`);
  await page.getByRole("button", { name: "加入並測試" }).click();
  await expect(page.getByRole("button", { name: /Claude Code/ })).toContainText(
    "可以用",
  );
  await page.getByRole("button", { name: "完成" }).click();

  const row = page.locator(".service-row", { hasText: "Claude Code" });
  await row.click();
  await expect(page.getByText("聊過一次之後就會顯示")).toBeVisible();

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

  // the manage page stays open while another page chats
  const chat = await context.newPage();
  await chat.goto("/#/");
  await chat
    .getByRole("navigation", { name: "側邊欄" })
    .getByRole("link", { name: "用量甲" })
    .click();
  const box = chat.getByLabel("訊息");
  await box.fill("嗨");
  await box.press("Enter");
  await expect(chat.locator(".reply .text")).toHaveText("ok");
  await chat.close();

  const panel = page.getByRole("region", { name: "方案用量" });
  await expect(
    panel.getByRole("progressbar", { name: "5 小時" }),
  ).toHaveAttribute("aria-valuenow", "32");
  await expect(
    panel.getByRole("progressbar", { name: "本週" }),
  ).toHaveAttribute("aria-valuenow", "18");
  await expect(panel).toContainText("32%");
  await expect(panel).toContainText("18%");
  await expect(panel).toContainText(/重置/);
  await expect(panel).toContainText(/週.\s\d\d:\d\d 重置/);
  await expect(row).toContainText("· 5 小時 32%");
  await page.screenshot({ path: `${SCREENS}/plan-usage.png` });
}

import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** The pretend agent program; no real agent CLI is ever started. */
const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);

async function addAgent(page: Page, card: RegExp, command: string) {
  await page.getByRole("button", { name: card }).click();
  await page.getByText("進階").click();
  await page.getByLabel("啟動指令").fill(command);
  await page.getByRole("button", { name: "加入並測試" }).click();
}

test("agent_chat_only", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/#/manage/models");
  await page.getByRole("button", { name: "加服務" }).click();
  await page.getByLabel("外接 Agent", { exact: true }).check();
  await expect(page.getByText("第一次會下載轉接器")).toHaveCount(2);

  await addAgent(page, /^Claude Code/, "no-such-agent-xyz --acp");
  await expect(page.getByRole("button", { name: /Claude Code/ })).toContainText(
    "沒安裝",
  );
  await addAgent(page, /^Codex/, `${FAKE} login`);
  const codex = page.getByRole("button", { name: /Codex/ });
  await expect(codex).toContainText("沒登入");
  await expect(codex).toContainText("請在主機上執行 codex login");
  await addAgent(page, /^Cursor/, `${FAKE} tool`);
  await expect(page.getByRole("button", { name: /Cursor/ })).toContainText(
    "出錯了",
  );
  await addAgent(page, /^Gemini CLI/, FAKE);
  await expect(page.getByRole("button", { name: /Gemini CLI/ })).toContainText(
    "可以用 · C 級",
  );
  await page.screenshot({ path: `${SCREENS}/agents.png` });
  await page.getByRole("button", { name: "完成" }).click();
  const row = page.locator(".service-row", { hasText: "Gemini CLI" });
  await expect(row).toContainText("雲端 · 訂閱");
  await expect(row).toContainText("可以用");
  await expect(
    page.locator(".service-row", { hasText: "Codex" }),
  ).toContainText("沒登入");
  await expect(
    page.locator(".service-row", { hasText: "Claude Code" }),
  ).toContainText("沒安裝");
  await row.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/models.png` });

  const list = (await (await context.request.get("/api/providers")).json()) as {
    providers: { id: number; name: string }[];
  };
  const gemini = list.providers.find((p) => p.name === "Gemini CLI");
  const bot = (await (
    await context.request.post("/api/bots", { data: { name: "外接甲" } })
  ).json()) as { id: number };
  const put = await context.request.put(`/api/bots/${bot.id}/models`, {
    data: {
      main: {
        provider_id: gemini?.id ?? 0,
        model: "default",
        thinking: "auto",
      },
      fallbacks: [],
    },
  });
  expect(put.ok()).toBeTruthy();

  await page.goto("/#/");
  await page
    .getByRole("navigation", { name: "側邊欄" })
    .getByRole("link", { name: "外接甲" })
    .click();
  const box = page.getByLabel("訊息");
  await box.fill("嗨");
  await box.press("Enter");
  await expect(page.locator(".reply .text")).toHaveText("one two three");
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await expect(page.locator(".msg-info")).not.toContainText("token");
  await box.fill("再一句");
  await box.press("Enter");
  await expect(page.locator(".reply .text")).toHaveCount(2);
});

test("agent_test_reason_survives_reload", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  const added = await context.request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: "opencode",
      launch: `${FAKE} crash`,
    },
  });
  const { id } = (await added.json()) as { id: number };
  const tested = await context.request.post(`/api/providers/${id}/test`, {
    data: {},
  });
  expect(((await tested.json()) as { state: string }).state).toBe("error");

  // a fresh page load still knows why it failed
  await page.goto("/#/manage/models");
  await page.reload();
  await page.locator(".service-row", { hasText: "OpenCode" }).click();
  await expect(page.locator(".test-why")).toContainText("boom");
  await page.screenshot({ path: `${SCREENS}/agent-test-reason.png` });
});

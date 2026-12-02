import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-p149-data");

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

async function seed(context: BrowserContext) {
  // saved, never called: the lists show their addresses and "還沒測試"
  for (const [name, base_url] of [
    ["Ollama", "http://127.0.0.1:11434/v1"],
    ["OpenRouter", "https://openrouter.ai/api/v1"],
  ]) {
    const r = await context.request.post("/api/providers", {
      data: { name, protocol: "openai", base_url },
    });
    expect(r.ok()).toBeTruthy();
  }
}

test("p149_screens_models_and_agents", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(context);
    await seed(context);
    const page = await context.newPage();
    await page.emulateMedia({ colorScheme: "light" });
    await page.goto("/#/manage/models");
    await page.getByRole("button", { name: "加服務" }).click();
    await page.getByLabel("外接 Agent", { exact: true }).check();
    await addAgent(page, /^Claude Code/, `${FAKE} usage models`);
    await expect(
      page.getByRole("button", { name: /Claude Code/ }),
    ).toContainText("可以用");
    await addAgent(page, /^Codex/, `${FAKE} login`);
    await addAgent(page, /^Gemini CLI/, FAKE);
    await addAgent(page, /^Cursor/, `${FAKE} tool`);
    await addAgent(page, /^OpenCode/, "no-such-agent-xyz --acp");
    await expect(page.getByRole("button", { name: /OpenCode/ })).toContainText(
      "沒安裝",
    );
    await page.screenshot({ path: `${SCREENS}/p149-add-agent.png` });
    await page.getByRole("button", { name: "完成" }).click();

    await page.screenshot({ path: `${SCREENS}/p149-service-list.png` });
    await page.locator(".service-row", { hasText: "Claude Code" }).click();
    await page.getByLabel("問題").fill("用一句話介紹你自己");
    await page.getByRole("button", { name: "試問一句" }).click();
    await expect(page.locator(".answer")).not.toHaveText("");
    await expect(page.locator(".ans-meta")).toContainText("秒");
    await expect(page.getByRole("region", { name: "用量" })).toContainText(
      "已用 32%",
    );
    await page.screenshot({ path: `${SCREENS}/p149-models.png` });
    await page.emulateMedia({ colorScheme: "dark" });
    await page.screenshot({ path: `${SCREENS}/p149-models-dark.png` });
  } finally {
    await context.close();
    await server.stop();
  }
});

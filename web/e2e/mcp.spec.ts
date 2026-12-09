import { spawnSync } from "node:child_process";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/**
 * 管理 › 技能 › MCP 連線: add a command server (the test server of the backend), give it to a Bot,
 * test it, switch it off and on, delete it. Everything it makes is removed again.
 */
test.describe.configure({ mode: "serial" });

const ROOT = path.resolve(import.meta.dirname, "../..");
const FAKE = path.join(ROOT, "target/debug/fake_mcp_server");
const NAME = "e2e-mcp";
const BOT = "MCP 小幫手";

type Listed = { servers: { id: number; name: string; enabled: boolean }[] };

let botId = 0;

async function clean(page: Page) {
  const list = (await (await page.request.get("/api/mcp")).json()) as Listed;
  for (const s of list.servers.filter((x) => x.name === NAME))
    await page.request.delete(`/api/mcp/${s.id}`);
  const { secrets } = (await (
    await page.request.get("/api/secrets")
  ).json()) as {
    secrets: { id: number; name: string }[];
  };
  for (const s of secrets.filter((x) => x.name.startsWith(`mcp ${NAME}`)))
    await page.request.delete(`/api/secrets/${s.id}`);
}

test.beforeAll(async ({ browser }) => {
  test.setTimeout(600_000);
  const built = spawnSync(
    "cargo",
    ["build", "-q", "-p", "anybot-mcp", "--bin", "fake_mcp_server"],
    { cwd: ROOT },
  );
  if (built.status !== 0)
    throw new Error("could not build the fake MCP server");
  const context = await browser.newContext();
  await login(context);
  const page = await context.newPage();
  await clean(page);
  const made = await context.request.post("/api/bots", { data: { name: BOT } });
  botId = ((await made.json()) as { id: number }).id;
  await context.close();
});

test.afterAll(async ({ browser }) => {
  const context = await browser.newContext();
  await login(context);
  const page = await context.newPage();
  await clean(page);
  if (botId) await context.request.delete(`/api/bots/${botId}`);
  await context.close();
});

test("add, test, switch and delete an MCP server", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/skills");
  const section = page.locator("section", {
    has: page.getByRole("heading", { name: "MCP 連線" }),
  });
  await expect(section).toBeVisible();
  await expect(section.getByText("接上外部的 MCP 伺服器")).toBeVisible();
  await section.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/mcp-empty.png` });

  await section.getByRole("button", { name: "新增連線" }).click();
  const dialog = page.getByRole("dialog", { name: "新增 MCP 連線" });
  await dialog.getByLabel("名稱").fill(NAME);
  await dialog.getByLabel("指令", { exact: true }).fill(FAKE);
  await dialog.getByRole("button", { name: "新增一列" }).click();
  await dialog.getByLabel("項目").fill("E2E_KEY");
  await dialog.getByLabel("值").fill("s3cret-value");
  await dialog.getByRole("switch", { name: /當作秘密/ }).click();
  await dialog.getByRole("switch", { name: BOT }).click();
  await page.screenshot({ path: `${SCREENS}/mcp-dialog.png` });
  await dialog.getByRole("button", { name: "儲存" }).click();

  // the connection is tested right away: its tools are listed, a read-only one tagged
  const tools = page.getByRole("dialog", { name: `${NAME} 的工具` });
  await expect(tools.getByText("echo", { exact: true })).toBeVisible();
  await expect(tools.getByText("add_note", { exact: true })).toBeVisible();
  await expect(tools.getByText("只讀").first()).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/mcp-list.png` });
  await tools.getByRole("button", { name: "關閉" }).click();

  const row = section.locator(".ui-list-row", { hasText: NAME });
  await expect(row.getByText(/個工具/)).toBeVisible();
  await expect(row.getByText(BOT)).toBeVisible();
  const { servers } = (await (
    await page.request.get("/api/mcp")
  ).json()) as Listed;
  expect(servers.find((s) => s.name === NAME)?.enabled).toBe(true);
  const { secrets } = (await (
    await page.request.get("/api/secrets")
  ).json()) as {
    secrets: { name: string }[];
  };
  expect(secrets.some((s) => s.name.startsWith(`mcp ${NAME}`))).toBe(true);

  // the narrow screen has nothing sticking out sideways
  await page.setViewportSize({ width: 390, height: 844 });
  await row.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/mcp-list-mobile.png` });
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  expect(wide).toBeLessThanOrEqual(0);
  await page.setViewportSize({ width: 1440, height: 900 });

  // switch it off and on again
  const off = row.getByRole("switch", { name: `${NAME}開啟` });
  await off.click();
  await expect(row.getByRole("switch", { name: `${NAME}關閉` })).toBeVisible();
  await row.getByRole("switch", { name: `${NAME}關閉` }).click();
  await expect(row.getByRole("switch", { name: `${NAME}開啟` })).toBeVisible();

  // test again from the menu
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "測試連線" }).click();
  await expect(tools.getByText("echo", { exact: true })).toBeVisible();
  await tools.getByRole("button", { name: "關閉" }).click();

  // delete: asked first, then the server and its secret are gone
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "刪除" }).click();
  await page
    .getByRole("dialog", { name: `刪除 ${NAME}？` })
    .getByRole("button", { name: "刪除" })
    .click();
  await expect(row).toHaveCount(0);
  const after = (await (await page.request.get("/api/mcp")).json()) as Listed;
  expect(after.servers.some((s) => s.name === NAME)).toBe(false);
  const left = (await (await page.request.get("/api/secrets")).json()) as {
    secrets: { name: string }[];
  };
  expect(left.secrets.some((s) => s.name.startsWith(`mcp ${NAME}`))).toBe(
    false,
  );
});

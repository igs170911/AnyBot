import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/**
 * 連接 App: the list of apps, and signing in to a service that asks for it (the test MCP server with
 * `--oauth`, whose page says yes at once), all the way back into AnyBot.
 */
const ROOT = path.resolve(import.meta.dirname, "../..");
const FAKE = path.join(ROOT, "target/debug/fake_mcp_server");
const DIR = path.join(SCREENS, "connect");
const NAME = "e2e-notes";

let service: ChildProcess;
let url = "";

type Listed = {
  servers: { id: number; name: string; signed_in: boolean }[];
};
const listed = async (page: Page) =>
  ((await (await page.request.get("/api/mcp")).json()) as Listed).servers;

test.beforeAll(async () => {
  test.setTimeout(600_000);
  mkdirSync(DIR, { recursive: true });
  const built = spawnSync(
    "cargo",
    ["build", "-q", "-p", "anybot-mcp", "--bin", "fake_mcp_server"],
    { cwd: ROOT },
  );
  if (built.status !== 0)
    throw new Error("could not build the fake MCP server");
  service = spawn(FAKE, ["--http", "--oauth"]);
  const port = await new Promise<string>((done) => {
    service.stdout?.once("data", (d: Buffer) =>
      done(d.toString().trim().replace("PORT=", "")),
    );
  });
  url = `http://127.0.0.1:${port}/mcp`;
});

test.afterAll(() => {
  service?.kill();
});

test("signing in at the service's page connects it, and a taken back sign-in asks again", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/skills");
  const section = page.locator("section", {
    has: page.getByRole("heading", { name: "MCP 連線" }),
  });
  await section.getByRole("button", { name: "連接 App" }).click();
  const apps = page.getByRole("dialog", { name: "連接 App" });
  await expect(apps.getByText("Jira / Confluence")).toBeVisible();
  await page.screenshot({
    animations: "disabled",
    path: `${DIR}/apps-1440.png`,
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({
    animations: "disabled",
    path: `${DIR}/apps-390.png`,
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await apps.getByRole("button", { name: "關閉" }).click();

  // a service of one's own: its address is enough, the rest is the same way
  await section.getByRole("button", { name: "新增連線" }).click();
  const dialog = page.getByRole("dialog", { name: "新增 MCP 連線" });
  await dialog.getByLabel("名稱").fill(NAME);
  await dialog.getByRole("radio", { name: "網址" }).click();
  await dialog.getByLabel("伺服器網址").fill(url);
  await dialog.getByRole("button", { name: "儲存" }).click();
  try {
    const signIn = page.getByRole("dialog", { name: `連接 ${NAME}` });
    const go = signIn.getByRole("link", { name: `到 ${NAME} 登入` });
    await expect(go).toBeVisible();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/sign-in-1440.png`,
    });
    const [other] = await Promise.all([
      context.waitForEvent("page"),
      go.click(),
    ]);
    await expect(
      other.getByRole("heading", { name: /連好了|Connected/ }),
    ).toBeVisible();
    await other.screenshot({ path: `${DIR}/back.png` });
    await other.close();

    const ready = page.getByRole("dialog", { name: `${NAME} 連好了` });
    await expect(ready.getByText(/Bot 多了 \d+ 個工具可以用/)).toBeVisible();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/ready-1440.png`,
    });
    await ready.getByRole("button", { name: "完成" }).click();
    const row = section.locator(".ui-list-row", { hasText: NAME });
    await expect(row.getByText(/個工具/)).toBeVisible();
    expect((await listed(page)).find((s) => s.name === NAME)?.signed_in).toBe(
      true,
    );

    // the person took it back at the service: the next look asks to sign in again
    await page.request.get(url.replace("/mcp", "/revoke"));
    await row.getByRole("button", { name: "更多" }).click();
    await page.getByRole("menuitem", { name: "測試連線" }).click();
    await expect(go).toBeVisible();
    await signIn.getByRole("button", { name: "取消" }).click();
    await expect(row.getByText("要先登入才能用")).toBeVisible();
    await row.scrollIntoViewIfNeeded();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/again-1440.png`,
    });
  } finally {
    for (const s of (await listed(page)).filter((x) => x.name === NAME))
      await page.request.delete(`/api/mcp/${s.id}`);
  }
});

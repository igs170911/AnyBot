import { spawnSync } from "node:child_process";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/**
 * MCP Apps: the (fake) model calls a tool of the test MCP server that has a screen; the screen opens in the
 * chat under the answer, reads the count, calls the tools only a screen may call (asking before the one that
 * changes things) and sends a message as the person. Everything it makes is removed again.
 */
test.describe.configure({ mode: "serial" });

const ROOT = path.resolve(import.meta.dirname, "../..");
const FAKE = path.join(ROOT, "target/debug/fake_mcp_server");
const NAME = "e2e-app";
const BOT = "畫面小幫手";

test.beforeAll(() => {
  test.setTimeout(600_000);
  const built = spawnSync(
    "cargo",
    ["build", "-q", "-p", "anybot-mcp", "--bin", "fake_mcp_server"],
    { cwd: ROOT },
  );
  if (built.status !== 0)
    throw new Error("could not build the fake MCP server");
});

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

async function look(page: Page, scheme: "light" | "dark") {
  await page.emulateMedia({ colorScheme: scheme });
  await page.waitForTimeout(400);
}

test("an_mcp_app_opens_in_the_chat_and_the_person_uses_it", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  // the first request calls the tool; every later one just answers
  const svc = await loopService((_s, n) =>
    n === 0
      ? { call: [{ name: `mcp__${NAME}__show_counter`, args: { start: 3 } }] }
      : { say: "好的" },
  );
  let bot = 0;
  let server = 0;
  try {
    await login(context, { bot: false });
    bot = await loopBot(context, BOT, svc);
    const made = await context.request.post("/api/mcp", {
      data: { name: NAME, transport: "stdio", command: FAKE, bots: [bot] },
    });
    expect(made.ok()).toBeTruthy();
    server = ((await made.json()) as { id: number }).id;

    await page.goto(`/#/chat/${bot}`);
    const box = page.getByLabel("訊息");
    await box.fill("打開計數器");
    await box.press("Enter");
    const card = page.locator(".mcp-app").last();
    await expect(card).toContainText(`${NAME} · show_counter`);
    const app = page.frameLocator("iframe.mcp-app-frame").last();
    await expect(app.locator("#count")).toHaveText("count 3");
    await expect(app.locator("#who")).toHaveText("AnyBot · show_counter");
    // the model was never offered the tools only a screen may call
    expect(svc.seen[0]?.tools).toContain(`mcp__${NAME}__show_counter`);
    expect(svc.seen[0]?.tools).not.toContain(`mcp__${NAME}__bump`);
    expect(svc.seen[0]?.tools).not.toContain(`mcp__${NAME}__peek`);
    await card.scrollIntoViewIfNeeded();
    // the card sits in the chat column like a diagram, not over the whole page
    const at = await card.boundingBox();
    const reply = await page.locator(".reply").first().boundingBox();
    expect(
      at && reply && at.x >= reply.x - 1 && at.width <= reply.width + 2,
    ).toBeTruthy();
    expect(at && at.width < 1000).toBeTruthy();
    await page.screenshot({ path: `${SCREENS}/mcpapp-light.png` });

    // peek only reads: no question
    await app.getByRole("button", { name: "peek" }).click();
    await expect(app.locator("#state")).toHaveText("peek done");
    // bump changes the count: the page asks first
    await app.getByRole("button", { name: "bump" }).click();
    const ask = page.getByRole("dialog", { name: "這個畫面要執行 bump" });
    await expect(ask).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/mcpapp-confirm.png` });
    await ask.getByRole("button", { name: "這次允許" }).click();
    await expect(app.locator("#count")).toHaveText("count 4");
    await expect(app.locator("#state")).toHaveText("bump done");

    // the theme follows: the screen gets the new colours
    await look(page, "dark");
    await page.screenshot({ path: `${SCREENS}/mcpapp-dark.png` });
    await look(page, "light");

    // the screen speaks for the person
    await app.getByRole("button", { name: "say it" }).click();
    await expect(page.locator(".msg-row.user").last()).toContainText(
      "計數是 4",
    );
    // the model gets it as the person's next message
    await expect.poll(() => svc.seen.length).toBeGreaterThan(2);
    expect(svc.seen.at(-1)?.user).toContain("計數是 4");
    await expect(page.locator(".reply")).toHaveCount(2);

    // a reload draws the screen again from what was stored
    await page.reload();
    const again = page.frameLocator("iframe.mcp-app-frame").first();
    await expect(again.locator("#count")).toHaveText("count 3");

    await page.setViewportSize({ width: 390, height: 844 });
    await page.locator(".mcp-app").first().scrollIntoViewIfNeeded();
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SCREENS}/mcpapp-mobile.png` });
  } finally {
    await svc.stop();
    if (server) await context.request.delete(`/api/mcp/${server}`);
    if (bot) await context.request.delete(`/api/bots/${bot}`);
    const list = (await (await context.request.get("/api/providers")).json()) as
      | { id: number; name: string }[]
      | { providers: { id: number; name: string }[] };
    const all = Array.isArray(list) ? list : list.providers;
    for (const p of all.filter((x) => x.name === `${BOT}服務`))
      await context.request.delete(`/api/providers/${p.id}`);
  }
});

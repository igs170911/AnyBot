import { rmSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, openDiagnostics, startServer } from "./helpers";

// FR-act-19
test("two_tabs_see_same_event", async ({ context }) => {
  await login(context);
  const a = await context.newPage();
  const b = await context.newPage();
  await openDiagnostics(a);
  await openDiagnostics(b);
  await a.getByRole("button", { name: "送一個測試事件" }).click();
  // its own line, not the newest one: other work on the shared server writes events in between
  const sent = (p: typeof a) =>
    p
      .getByRole("list", { name: "最近事件" })
      .locator("li", { hasText: "test 測試" });
  await expect(sent(a)).toHaveCount(1);
  await expect(sent(b)).toHaveCount(1);
  // the same event, number and all
  expect(await sent(b).textContent()).toBe(await sent(a).textContent());
});

test("offline_then_online_catches_up", async ({ browser }) => {
  // Its own server, so it can be stopped and started again.
  const dir = path.resolve(
    import.meta.dirname,
    "../../target/e2e-restart-data",
  );
  rmSync(dir, { recursive: true, force: true });
  let server = await startServer(dir);
  try {
    const mine = await browser.newContext({ baseURL: server.url });
    await login(mine);
    const page = await mine.newPage();
    await openDiagnostics(page);
    await expect(page.getByText("重新連線中…")).toHaveCount(0);

    // Keep the page from reconnecting until the event is written, so the
    // only way it can get the event is the replay after reconnecting.
    let tries = 0;
    await page.route("**/api/events*", (route) => {
      tries++;
      return route.abort();
    });
    await server.stop();
    await expect(page.getByText("重新連線中…")).toBeVisible({
      timeout: 20_000,
    });

    server = await startServer(dir);
    const text = `斷線時 ${Date.now()}`;
    const sent = await mine.request.post(`${server.url}/api/test-event`, {
      data: { client_id: "e2e-restart", text },
    });
    expect(sent.ok()).toBe(true);
    const list = page.getByRole("list", { name: "最近事件" });
    // it tries again with the server back up, and still gets nothing
    const before = tries;
    await expect.poll(() => tries, { timeout: 30_000 }).toBeGreaterThan(before);
    await expect(list).not.toContainText(text);

    await page.unroute("**/api/events*");
    await expect(page.getByText("重新連線中…")).toHaveCount(0, {
      timeout: 30_000,
    });
    await expect(list).toContainText(text, { timeout: 30_000 });
    await expect(list.locator("li", { hasText: text })).toHaveCount(1);
    await mine.close();
  } finally {
    await server.stop();
  }
});

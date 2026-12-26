import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** 「寫程式」 that looks after its own work: the project's command after changes, the changed page opened, and `/review` with what it finds on the lines. */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-code-review");
const APP = path.join(DIR, "shop");
const CART = path.join(APP, "cart.mjs");
const FILES = {
  "cart.mjs":
    "export function total(items) {\n  let sum = 0;\n  for (const it of items) sum -= it.price;\n  return sum;\n}\n",
  "check.mjs": `import { total } from "./cart.mjs";
const got = total([{ price: 2 }, { price: 3 }]);
if (got !== 5) throw new Error("total should be 5, got " + got);
`,
  "package.json":
    '{ "private": true, "scripts": { "test": "node check.mjs" } }',
  "page.html": "<title>shop</title><h1>Shop</h1>\n",
};

test.beforeEach(() => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(APP, { recursive: true });
  for (const [name, text] of Object.entries(FILES))
    writeFileSync(path.join(APP, name), text);
});
test.afterAll(() => rmSync(DIR, { recursive: true, force: true }));

const call = (name: string, args: unknown) => ({ call: [{ name, args }] });
const edit = (file: string, old_text: string, new_text: string) =>
  call("edit_file", { path: file, old_text, new_text });

const works = (site: string) => (s: Seen) => {
  if (s.user.includes("【檢查改動】") && !s.user.includes("請照這些留言")) {
    if (s.results === 0) return call("read_changes", {});
    if (s.results === 1)
      return call("mark_change", {
        path: "cart.mjs",
        line: 3,
        text: "price 是文字時會變成接字串，例如「2」加「3」得到 23。先用 Number() 轉。",
      });
    return { say: "找到 1 個：cart.mjs:3 的 price 是文字時總價會錯。" };
  }
  if (s.results === 0)
    return edit("cart.mjs", "sum -= it.price", "sum += it.price * 2");
  if (s.results === 1 && !s.user.includes("沒過"))
    return { say: "總價修好了。" };
  if (s.results === 1) return edit("cart.mjs", "it.price * 2", "it.price");
  if (!s.user.includes("標題")) return { say: "總價改用加的，測試通過。" };
  if (s.results === 2) return edit("page.html", "<h1>Shop", "<h1>Sale");
  if (s.results === 3 && !s.user.includes("還沒看過實際"))
    return { say: "標題改好了。" };
  if (s.results === 3) return call("browser", { action: "open", url: site });
  if (!s.user.includes("請照這些留言"))
    return { say: "標題改成 Sale，頁面看過了。" };
  if (!s.toolOut.includes("Number(it.price)") && s.results < 7)
    return edit("cart.mjs", "sum += it.price", "sum += Number(it.price)");
  return { say: "會先轉成數字了。" };
};

const shot = (page: Page, name: string) =>
  page.screenshot({
    path: path.join(SCREENS, `${name}.png`),
    animations: "disabled",
  });

async function say(page: Page, text: string) {
  await page.locator(".composer textarea").fill(text);
  await page.keyboard.press("Enter");
}

// INV-after-1, INV-after-2, INV-review-1, INV-review-2
test("a failing check is mended, a changed page is looked at, and a review marks the line it is wrong on", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const web = createServer((_, res) => {
    res.setHeader("content-type", "text/html");
    res.end(readFileSync(path.join(APP, "page.html")));
  });
  await new Promise<void>((r) => web.listen(0, "127.0.0.1", r));
  const site = `http://127.0.0.1:${(web.address() as AddressInfo).port}/`;
  const svc = await loopService(works(site));
  const bot = await loopBot(context, "工程師", svc);
  try {
    const may = await context.request.put("/api/gate/capabilities", {
      data: { bot, capability: "files", level: "develop" },
    });
    expect(may.ok()).toBe(true);
    const made = await context.request.post(`/api/bots/${bot}/threads`, {
      data: { project: APP },
    });
    const { id } = (await made.json()) as { id: number };

    // the person says what has to pass
    await page.goto("/#/code");
    await page.getByRole("button", { name: "shop 改完自動跑的指令" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("textbox").fill("npm test");
    // the box is right under its words
    const words = await dialog.getByText("留空就不跑").boundingBox();
    const box = await dialog.getByRole("textbox").boundingBox();
    expect((box?.y ?? 0) - (words?.y ?? 0) - (words?.height ?? 0)).toBeLessThan(
      24,
    );
    await shot(page, "code-after-dialog");
    await dialog.getByRole("button", { name: "儲存" }).click();
    await expect(page.getByText("改完自動跑：npm test")).toBeVisible();
    await shot(page, "code-after-set");

    // the Bot said it was done too early
    await page.goto(`/#/chat/${bot}/${id}`);
    await say(page, "總價算錯了，修好");
    await expect(answerNow(page)).toContainText("測試通過");
    expect(() =>
      execFileSync("node", ["check.mjs"], { cwd: APP }),
    ).not.toThrow();
    const told = svc.seen.find((s) => s.user.includes("沒過"));
    expect(told?.user).toContain("total should be 5, got 10");
    await shot(page, "code-after-mended");

    await say(page, "標題改成 Sale");
    await expect(answerNow(page)).toContainText("頁面看過了", {
      timeout: 30_000,
    });
    const saw = svc.seen.find((s) => s.toolOut.includes("Sale"));
    expect(saw?.toolOut).toBeTruthy();

    await say(page, "/review");
    await expect(answerNow(page)).toContainText("找到 1 個");
    const review = svc.seen.find((s) => s.user.includes("【檢查改動】"));
    expect(review?.tools).not.toContain("edit_file");
    expect(review?.user).toContain("總價算錯了，修好");
    await page.locator(".changes-btn").click();
    const drawer = page.getByRole("complementary", { name: "改動" });
    const found = drawer.getByLabel("檢查在 cart.mjs:3 找到的問題");
    await expect(found).toContainText("接字串");
    await shot(page, "code-review");
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(found).toBeVisible();
    const over = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(over).toBeLessThanOrEqual(0);
    await shot(page, "code-review-phone");
    await page.setViewportSize({ width: 1440, height: 900 });

    await found.getByRole("button", { name: "請它修" }).click();
    await expect(found).toHaveCount(0);
    await drawer.getByRole("button", { name: "送出 1 則留言" }).click();
    await expect(answerNow(page)).toContainText("先轉成數字");
    expect(readFileSync(CART, "utf8")).toContain("Number(it.price)");
    await expect(page.getByRole("region", { name: "權限核准" })).toHaveCount(0);
  } finally {
    await svc.stop();
    web.closeAllConnections();
    web.close();
    await context.request.delete(`/api/bots/${bot}`);
  }
});

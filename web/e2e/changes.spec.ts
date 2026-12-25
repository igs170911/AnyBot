import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** 「改動」: see what a conversation changed, ask for more on a line, and put the files back. */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-changes");
const APP = path.join(DIR, "shop-app");
const CART = path.join(APP, "src/cart.mjs");
const MINE = path.join(APP, "README.md");
const BAD = `export function total(items) {
  let sum = 0;
  for (const it of items) sum -= it.price;
  return sum;
}
`;

test.beforeEach(() => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(path.dirname(CART), { recursive: true });
  writeFileSync(CART, BAD);
  writeFileSync(MINE, "# shop\n");
  writeFileSync(
    path.join(APP, "package.json"),
    '{ "private": true, "scripts": { "test": "node --check src/cart.mjs" } }',
  );
});
test.afterAll(() => rmSync(DIR, { recursive: true, force: true }));

const edit = (old_text: string, new_text: string) => ({
  call: [
    { name: "edit_file", args: { path: "src/cart.mjs", old_text, new_text } },
  ],
});

const runs = { call: [{ name: "shell", args: { command: "npm test" } }] };

/** First mends the sum; asked by a note on a line, also counts how many. */
const works = (s: Seen) => {
  if (s.results === 0)
    return { call: [{ name: "read_file", args: { path: "src/cart.mjs" } }] };
  if (s.results === 1) return edit("sum -= it.price", "sum += it.price");
  if (s.results === 2) return runs;
  const noted = s.user.includes("src/cart.mjs:3");
  if (!noted) return { say: "總價改成用加的了，測試通過。" };
  if (s.results === 3) return edit("it.price;", "it.price * it.count;");
  if (s.results === 4) return runs;
  return { say: "數量也算進去了，測試通過。" };
};

const shot = (page: Page, name: string) =>
  page.screenshot({
    path: path.join(SCREENS, `${name}.png`),
    animations: "disabled",
  });

async function noSideways(page: Page) {
  const over = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  expect(over).toBeLessThanOrEqual(0);
}

/** The ⋯ menu of the first message, and 「把檔案退回到這裡」 in it. */
async function rewindFirst(page: Page) {
  const row = page.locator(".msg-row.user").first();
  await row.hover();
  await row.locator(".msg-more").click();
  await page.getByRole("menuitem", { name: "把檔案退回到這裡" }).click();
}

// INV-work-4
test("changes are seen, a note on a line is worked on, and the files go back without touching the person's", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await loopService(works);
  const bot = await loopBot(context, "工程師", svc);
  try {
    const made = await context.request.post(`/api/bots/${bot}/threads`, {
      data: { project: APP },
    });
    expect(made.ok()).toBe(true);
    const { id } = (await made.json()) as { id: number };
    // it may change files there without asking
    const may = await context.request.put("/api/gate/capabilities", {
      data: { bot, capability: "files", level: "develop" },
    });
    expect(may.ok()).toBe(true);
    await page.goto(`/#/chat/${bot}/${id}`);
    await page.locator(".composer textarea").fill("總價算錯了，修好");
    await page.keyboard.press("Enter");
    await expect(answerNow(page)).toContainText("用加的了");

    const button = page.locator(".changes-btn");
    await expect(button).toHaveText("+1 −1");
    await button.click();
    const drawer = page.getByRole("complementary", { name: "改動" });
    await expect(drawer.getByText("sum += it.price")).toBeVisible();
    await shot(page, "changes-open");
    await drawer
      .getByRole("button", { name: "在 src/cart.mjs:3 留言", exact: true })
      .click();
    await drawer.getByRole("textbox").fill("也要乘上數量 it.count");
    await shot(page, "changes-note");
    await drawer.getByRole("button", { name: "留言", exact: true }).click();
    await drawer.getByRole("button", { name: "送出 1 則留言" }).click();
    await expect(answerNow(page)).toContainText("數量也算進去了");
    await expect(drawer.getByText("it.price * it.count")).toBeVisible();
    await shot(page, "changes-after-note");
    await page.keyboard.press("Escape");
    await expect(drawer).toHaveCount(0);

    // only the Bot's file differs: it goes back at once, and comes again
    const fixed = readFileSync(CART, "utf8");
    await rewindFirst(page);
    await expect(page.getByText("已把 1 個檔案退回。")).toBeVisible();
    expect(readFileSync(CART, "utf8")).toBe(BAD);
    await expect(page.locator(".composer textarea")).toHaveValue(
      "總價算錯了，修好",
    );
    await expect(button).toHaveCount(0);
    // and the chat keeps a line about it
    await expect(page.getByText("已把專案的 1 個檔案退回")).toHaveCount(1);
    await shot(page, "changes-rewound");
    await page.getByRole("button", { name: "復原" }).click();
    await expect(page.getByText("已復原，檔案回到退回之前。")).toBeVisible();
    expect(readFileSync(CART, "utf8")).toBe(fixed);

    // the person wrote in a file too: asked first, and left alone
    writeFileSync(MINE, "# shop\n\n我自己寫的\n");
    await rewindFirst(page);
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByLabel("README.md")).not.toBeChecked();
    await shot(page, "changes-ask");
    await dialog.getByRole("button", { name: "退回" }).click();
    await expect(page.getByText("已把 1 個檔案退回。")).toBeVisible();
    expect(readFileSync(CART, "utf8")).toBe(BAD);
    expect(readFileSync(MINE, "utf8")).toContain("我自己寫的");
    await page.getByRole("button", { name: "復原" }).click();
    await expect.poll(() => readFileSync(CART, "utf8")).toBe(fixed);

    await page.setViewportSize({ width: 390, height: 844 });
    await noSideways(page);
    await shot(page, "changes-chat-phone");
    await button.click();
    await expect(drawer.getByText("it.price * it.count")).toBeVisible();
    await noSideways(page);
    await shot(page, "changes-open-phone");
    await drawer.getByRole("button", { name: "關閉" }).click();
    await rewindFirst(page);
    await expect(dialog).toBeVisible();
    await noSideways(page);
    await shot(page, "changes-ask-phone");
  } finally {
    await svc.stop();
    await context.request.delete(`/api/bots/${bot}`);
  }
});

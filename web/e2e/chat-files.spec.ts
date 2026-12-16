import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, SCREENS, startServer, type TestServer } from "./helpers";
import { type LoopSvc, loopBot, loopService, type Move } from "./loopHelpers";

/** The files a Bot wrote or changed show as cards under its answer. */

const DIR = path.resolve(
  import.meta.dirname,
  "../../target/e2e-chatfiles-data",
);
const WORK = path.resolve(
  import.meta.dirname,
  "../../target/e2e-chatfiles-work",
);

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

/** Makes one file, changes another, reads both back (an unchecked edit is sent back), answers. */
const script = (s: { results: number }): Move => {
  if (s.results === 0)
    return {
      call: [
        {
          name: "edit_file",
          args: {
            path: "new.md",
            old_text: "",
            new_text: "# 新的\n\n內容一\n",
          },
        },
        {
          name: "edit_file",
          args: { path: "old.md", old_text: "舊字", new_text: "新字" },
        },
      ],
      say: "我來改。",
    };
  if (s.results === 2)
    return {
      call: [
        { name: "read_file", args: { path: "new.md" } },
        { name: "read_file", args: { path: "old.md" } },
      ],
    };
  return { say: "兩個檔案都弄好了。" };
};

let ctx: {
  server: TestServer;
  context: BrowserContext;
  bot: number;
  svc: LoopSvc;
} | null = null;

test.afterEach(async () => {
  if (!ctx) return;
  await ctx.context.request
    .delete(`/api/bots/${ctx.bot}`)
    .catch(() => undefined);
  await ctx.context.close();
  await ctx.svc.stop();
  await ctx.server.stop();
  ctx = null;
});

// FR-out-5
test("files a Bot made or changed show under its answer, open and download", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  rmSync(DIR, { recursive: true, force: true });
  rmSync(WORK, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  mkdirSync(WORK, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  writeFileSync(path.join(WORK, "old.md"), "這是舊字的檔案\n");
  const server = await startServer(DIR);
  const svc = await loopService((s): Move => script(s));
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
  await login(context);
  const bot = await loopBot(context, "檔案卡Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": WORK,
    "bot.permission_mode": "allow_all",
  });
  ctx = { server, context, bot, svc };
  const page = await context.newPage();
  await page.goto(`/#/chat/${bot}`);
  await say(page, "幫我弄兩個檔案");
  await expect(page.locator(".reply .text").last()).toContainText("弄好了");

  const cards = page.locator(".fc");
  await expect(cards).toHaveCount(2);
  await expect(cards.filter({ hasText: "new.md" })).toContainText("新建");
  await expect(cards.filter({ hasText: "old.md" })).toContainText("改過");
  await page.screenshot({ path: `${SCREENS}/chat-files-desktop.png` });

  await cards
    .filter({ hasText: "new.md" })
    .getByRole("button", { name: "new.md" })
    .click();
  const dialog = page.getByRole("dialog", { name: "new.md" });
  await expect(dialog.getByRole("heading", { name: "新的" })).toBeVisible();
  await dialog.getByRole("button", { name: "關閉" }).click();

  const [dl] = await Promise.all([
    page.waitForEvent("download"),
    cards
      .filter({ hasText: "old.md" })
      .getByRole("link", { name: /下載/ })
      .click(),
  ]);
  const saved = readFileSync((await dl.path()) ?? "", "utf8");
  expect(saved).toBe("這是新字的檔案\n");

  // the file goes away: the card says so instead of opening
  rmSync(path.join(WORK, "new.md"));
  await cards
    .filter({ hasText: "new.md" })
    .getByRole("button", { name: "new.md" })
    .click();
  await expect(cards.filter({ hasText: "new.md" })).toContainText("已經不在了");

  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator(".fc").first()).toBeVisible();
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(wide).toBe(false);
  await page.screenshot({ path: `${SCREENS}/chat-files-phone.png` });
});

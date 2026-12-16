import {
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, pick, SCREENS, startServer } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** Tasks, usage, output files and the files page, on a server of their own. */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-outputs-data");
const WORK = path.resolve(import.meta.dirname, "../../target/e2e-outputs-work");
// a 1x1 picture
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

/**
 * The Bot reads, edits and runs, reads its edit back (a change nobody looked at again is sent
 * back to be checked, twice, and each send-back is one more answer with usage), hands over two
 * files, and answers once. Only that answer carries usage (50 in + 8 out), so the task shows
 * exactly one model call's worth: 58 token.
 */
const script = (s: { results: number }): Move => {
  if (s.results === 0)
    return {
      call: [
        { name: "read_file", args: { path: "notes.md" } },
        {
          name: "edit_file",
          args: {
            path: "report.md",
            old_text: "",
            new_text: "# 週報\n\n- 完成了三件事\n",
          },
        },
        { name: "shell", args: { command: "echo built" } },
      ],
      say: "我來整理。",
    };
  if (s.results === 3)
    return { call: [{ name: "read_file", args: { path: "report.md" } }] };
  if (s.results === 4)
    return {
      call: [
        { name: "send_file", args: { path: "report.md" } },
        { name: "send_file", args: { path: "pic.png" } },
      ],
    };
  return { say: "交付完成，報告和圖片都放進聊天了。" };
};

async function setup(browser: import("@playwright/test").Browser) {
  rmSync(DIR, { recursive: true, force: true });
  rmSync(WORK, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  mkdirSync(WORK, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  writeFileSync(path.join(WORK, "notes.md"), "要整理的筆記\n");
  writeFileSync(path.join(WORK, "pic.png"), PNG);
  writeFileSync(path.join(WORK, "leftover.txt"), "Bot 做了但沒有交的檔案\n");
  const server = await startServer(DIR);
  const svc = await loopService((s): Move => script(s));
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  // the first-use tips sit over the corner of the chat: they are read already
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
  await login(context);
  const bot = await loopBot(context, "交付Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": WORK,
    "bot.permission_mode": "allow_all",
  });
  return { server, svc, context, bot };
}

async function price(context: BrowserContext) {
  const list = (await (await context.request.get("/api/providers")).json()) as {
    providers: { id: number; name: string }[];
  };
  const id = list.providers.find((p) => p.name === "交付Bot服務")?.id ?? 0;
  const r = await context.request.put(`/api/usage/prices/${id}`, {
    data: { price_in: 3, price_out: 15 },
  });
  expect(r.ok()).toBeTruthy();
}

// FR-act-9, FR-act-13, FR-out-5, FR-out-12
test("a turn that reads, edits, runs and sends shows on the task, usage and files pages", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const { server, svc, context, bot } = await setup(browser);
  try {
    await price(context);
    const page = await context.newPage();
    await page.goto(`/#/chat/${bot}`);
    await say(page, "整理一份週報給我");
    await expect(page.locator(".reply .text").last()).toContainText("交付完成");

    // the file cards in the chat
    const cards = page.locator(".fc");
    await expect(cards).toHaveCount(2);
    await expect(cards.first()).toContainText("report.md");
    await expect(cards.nth(1).locator("img.fc-thumb")).toBeVisible();
    await expect(
      cards.first().locator('.ticks [data-viewed="false"]'),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/file-card.png` });
    // opening it: the preview shows it, the card gets its second tick
    await cards.first().getByRole("button", { name: "report.md" }).click();
    const dialog = page.getByRole("dialog", { name: "report.md" });
    await expect(dialog.getByRole("heading", { name: "週報" })).toBeVisible();
    await expect(dialog).toContainText("SHA-256");
    await dialog.getByRole("button", { name: "關閉" }).click();
    await expect(
      cards.first().locator('.ticks [data-viewed="true"]'),
    ).toBeVisible();
    await cards.first().locator(".ticks").click();
    await expect(page.locator(".views-pop")).toContainText(/\d\d:\d\d/);
    await page.mouse.click(4, 450);
    await expect(page.locator(".views-pop")).toHaveCount(0);
    // a download is the same bytes
    const [dl] = await Promise.all([
      page.waitForEvent("download"),
      cards.first().getByRole("link", { name: /下載/ }).click(),
    ]);
    const saved = readFileSync((await dl.path()) ?? "", "utf8");
    expect(saved).toBe("# 週報\n\n- 完成了三件事\n");
    expect(readFileSync(path.join(WORK, "report.md"), "utf8")).toBe(saved);

    // the task page: the three kinds, tokens and cost
    await page.goto("/#/activity");
    const row = page.locator(".tk");
    await expect(row).toHaveCount(1);
    await expect(row).toContainText("整理一份週報給我");
    await expect(row).toContainText("完成");
    await page.screenshot({ path: `${SCREENS}/tasks.png` });
    await row.locator(".tk-line").click();
    const did = page.getByRole("region", { name: "做了什麼" });
    await expect(did.getByRole("region", { name: "看了" })).toContainText(
      "notes.md",
    );
    await expect(did.getByRole("region", { name: "改了" })).toContainText(
      "report.md",
    );
    await expect(did.getByRole("region", { name: "執行了" })).toContainText(
      "echo built",
    );
    await expect(did.getByRole("region", { name: "對外送出" })).toContainText(
      "pic.png",
    );
    await expect(did).toContainText("58 token");
    await expect(did).toContainText("約 $");
    await page.screenshot({ path: `${SCREENS}/task-detail.png` });
    // filters: another Bot's tasks are not this one's
    await pick(page, "狀態", "失敗");
    await expect(page.getByText("沒有符合的任務")).toBeVisible();
    await pick(page, "狀態", "所有狀態");
    await expect(row).toHaveCount(1);
    await page.getByRole("button", { name: "打開這段對話" }).click();
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+\/\d+$/);

    // the usage page shows today
    await page.goto("/#/usage");
    await expect(page.getByTestId("us-input")).not.toHaveText("0");
    await expect(page.getByTestId("us-cost")).not.toHaveText("$0");
    const today = new Date();
    const stamp = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}-${String(today.getDate()).padStart(2, "0")}`;
    await expect(page.locator(".ui-section", { hasText: stamp })).toContainText(
      "交付Bot",
    );
    await expect(
      page.locator(".ui-section", { hasText: "用了哪些工具" }),
    ).toContainText("send_file ×2");
    await page.screenshot({ path: `${SCREENS}/usage.png` });

    // the files page: filter, search, layout, the work folder
    await page.goto("/#/outputs");
    await expect(page.locator(".fi")).toHaveCount(2);
    await pick(page, "種類", "圖片");
    await expect(page.locator(".fi")).toHaveCount(1);
    await expect(page.locator(".fi")).toContainText("pic.png");
    await pick(page, "種類", "所有種類");
    await page.getByLabel("用檔名搜尋").fill("report");
    await expect(page.locator(".fi")).toHaveCount(1);
    await page.getByLabel("用檔名搜尋").fill("");
    await expect(page.locator(".fi")).toHaveCount(2);
    await page.screenshot({ path: `${SCREENS}/files-page.png` });
    await page.getByRole("button", { name: "清單" }).click();
    await expect(page.locator(".fi-list")).toHaveAttribute(
      "data-layout",
      "list",
    );
    await page.getByRole("radio", { name: "工作資料夾" }).check();
    await pick(page.getByRole("main"), "Bot", "交付Bot");
    await expect(
      page.getByRole("button", { name: /^leftover\.txt/ }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/workdir-browse.png` });
    await page.getByRole("button", { name: /^notes\.md/ }).click();
    await expect(page.getByRole("dialog", { name: "notes.md" })).toContainText(
      "要整理的筆記",
    );
    await page.screenshot({ path: `${SCREENS}/workdir-preview.png` });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "關閉" })
      .click();
    await page.getByRole("button", { name: /^leftover\.txt/ }).click();
    await expect(
      page.getByRole("dialog", { name: "leftover.txt" }),
    ).toContainText("沒有交的檔案");
    await page.keyboard.press("Escape");

    // the sidebar: 檔案 has an entry; 任務 has none for now (#374) but its
    // route still opens
    await page.goto("/#/activity");
    await expect(
      page
        .getByRole("navigation", { name: "側邊欄" })
        .getByRole("link", { name: "任務" }),
    ).toHaveCount(0);
    await expect(
      page
        .getByRole("navigation", { name: "側邊欄" })
        .getByRole("link", { name: "檔案" }),
    ).toBeVisible();

    // the phone: tab bar and the page
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/");
    await expect(
      page
        .getByRole("navigation", { name: "主選單" })
        .getByRole("link", { name: "檔案" }),
    ).toBeVisible();
    await page
      .getByRole("navigation", { name: "主選單" })
      .getByRole("link", { name: "檔案" })
      .click();
    await expect(page.locator(".fi")).toHaveCount(2);
    await page.screenshot({ path: `${SCREENS}/files-phone.png` });
  } finally {
    await context.close();
    await svc.stop();
    await server.stop();
  }
});

// FR-out-4
test("a file attached to a message is also copied into the work folder's inbox", async ({
  browser,
}) => {
  const { server, svc, context, bot } = await setup(browser);
  try {
    const up = await context.request.post("/api/attachments?name=photo.png", {
      data: PNG,
    });
    const att = (await up.json()) as { id: string };
    const thread = (await (
      await context.request.get(`/api/bots/${bot}/thread`)
    ).json()) as {
      id?: number;
      thread?: { id: number };
    };
    const id = thread.id ?? thread.thread?.id ?? 0;
    const sent = await context.request.post(`/api/threads/${id}/messages`, {
      data: { client_id: "inbox-1", text: "看這張", attachments: [att.id] },
    });
    expect(sent.ok()).toBeTruthy();
    expect(existsSync(path.join(WORK, "inbox/photo.png"))).toBe(true);
    // it is on the files page as yours
    const page = await context.newPage();
    await page.goto("/#/outputs");
    const mine = page.locator(".fi", { hasText: "photo.png" });
    await expect(mine).toContainText("你傳的");
  } finally {
    await context.close();
    await svc.stop();
    await server.stop();
  }
});

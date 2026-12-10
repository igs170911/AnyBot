import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

async function chooseLanguage(page: Page, name: string) {
  await page.goto("/#/manage/system");
  // 「語言」 is the last row of the 外觀 card
  await page
    .locator("fieldset", { hasText: "English" })
    .getByText(name, { exact: true })
    .click();
}

// FR-set-13
test("language_switch_shows_english_then_back_to_chinese", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await chooseLanguage(page, "English");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByRole("heading", { name: "Manage" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/i18n-en-manage.png` });

  // it is a saved device setting: still English after a reload
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");

  await page.goto("/#/");
  await expect(page.getByRole("navigation", { name: "Sidebar" })).toBeVisible();
  // the last line under each Bot is what earlier tests said in their chats, and Bot and group
  // names are what they named them (goal.spec makes 「要你處理Bot」), so both are left out; only
  // the interface words must be English
  const rail = await page
    .getByRole("navigation", { name: "Sidebar" })
    .evaluate((nav) => {
      const copy = nav.cloneNode(true) as HTMLElement;
      for (const el of copy.querySelectorAll(".last-line, .name")) el.remove();
      return copy.textContent;
    });
  expect(rail).toContain("Manage");
  expect(rail).not.toMatch(/管理|你|沒有/);
  await page.screenshot({ path: `${SCREENS}/i18n-en-chat-home.png` });

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/");
  await expect(
    page.getByRole("navigation", { name: "Main menu" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/i18n-en-phone.png` });

  await page.setViewportSize({ width: 1440, height: 900 });
  await chooseLanguage(page, "繁體中文");
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-Hant");
  await expect(page.getByRole("heading", { name: "管理" })).toBeVisible();
});

const CJK = /[㐀-鿿]/;
/** The starter Bot, the fake model's thread title and a tool's own result line (the model reads it too) and the rule patterns that match page text are data, not interface words. */
const OWN_DATA =
  /起步 Bot|卡片(?:desktop|phone)|展開(?:desktop|phone)|標題|已新建|（\d+ 行）|服務|text:[\w|㐀-鿿]+/g;

/** The text of a region, plus its labels, hints and placeholders. */
async function wordsIn(page: Page, selector: string): Promise<string> {
  return page.locator(selector).evaluate((live) => {
    // the sidebar lists every Bot of the shared test server, named in Chinese
    const root = live.cloneNode(true) as HTMLElement;
    // (and the Bot checkboxes of the secret dialog and the secret rows left by other specs, named by the user)
    for (const own of root.querySelectorAll(
      "nav, .secret-bots .ui-field-row, .secret-list",
    ))
      own.remove();
    return [
      root.textContent ?? "",
      ...[...root.querySelectorAll("[aria-label],[title],[placeholder]")].map(
        (e) =>
          [
            e.getAttribute("aria-label"),
            e.getAttribute("title"),
            e.getAttribute("placeholder"),
          ].join(" "),
      ),
    ].join(" ");
  });
}

test("chat_face_and_security_read_in_english", async ({ page, context }) => {
  const dir = path.resolve(
    import.meta.dirname,
    `../../target/e2e-work/i18n-${Date.now()}`,
  );
  mkdirSync(dir, { recursive: true });
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return {
        call: [
          {
            name: "edit_file",
            args: { path: "note.txt", old_text: "", new_text: "hello\n" },
          },
        ],
      };
    return { say: "All done, the note is written." };
  });
  try {
    await login(context);
    await page.setViewportSize({ width: 1440, height: 900 });
    const bot = await loopBot(context, "Helper", svc, {
      "bot.tools.files": true,
      "bot.work_dir": dir,
      "bot.permission_mode": "allow_all",
    });
    await chooseLanguage(page, "English");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");

    // a chat: an answer with steps, then a failed answer's card
    await page.goto(`/#/chat/${bot}`);
    const box = page.getByLabel("Message", { exact: true });
    await box.fill("Write a note");
    await box.press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText("All done");
    await page.locator(".reply .text").first().hover();
    await page.locator(".msg-row:not(.user) .msg-more").first().click();
    await page.getByRole("menuitem", { name: /Show steps/ }).click();
    await expect(page.locator(".step-line")).toHaveCount(1);
    const dead = await context.request.post("/api/providers", {
      data: {
        name: "Unplugged",
        protocol: "openai",
        base_url: "http://127.0.0.1:9/v1",
      },
    });
    const deadId = ((await dead.json()) as { id: number }).id;
    await context.request.put(`/api/bots/${bot}/models`, {
      data: {
        main: { provider_id: deadId, model: "m", thinking: "auto" },
        fallbacks: [],
      },
    });
    await box.fill("Write another note");
    await box.press("Enter");
    await expect(page.locator(".err-card")).toBeVisible({ timeout: 20_000 });
    await page.waitForTimeout(600);
    const chatWords = await wordsIn(page, "body");
    expect(chatWords.replace(OWN_DATA, "")).not.toMatch(CJK);
    await page.screenshot({ path: `${SCREENS}/i18n-en-chat.png` });

    // the face editor
    await page.goto(`/#/manage/bot/${bot}`);
    await page.getByRole("button", { name: "Edit face" }).first().click();
    const editor = page.getByRole("dialog", { name: "Edit face" });
    await expect(editor).toBeVisible();
    await expect(editor.getByRole("tab", { name: "Wardrobe" })).toBeVisible();
    expect(await wordsIn(page, ".fe-overlay")).not.toMatch(CJK);
    await page.screenshot({ path: `${SCREENS}/i18n-en-face.png` });
    await editor.getByRole("button", { name: "Close" }).click();

    // the security page, with the new-secret dialog open
    await page.goto("/#/manage/security");
    await expect(page.getByRole("heading", { name: "Secrets" })).toBeVisible();
    await page.getByRole("button", { name: "New", exact: true }).click();
    await expect(
      page.getByRole("dialog", { name: "New secret" }),
    ).toBeVisible();
    expect((await wordsIn(page, "body")).replace(OWN_DATA, "")).not.toMatch(
      CJK,
    );
    await page.screenshot({ path: `${SCREENS}/i18n-en-security.png` });
    await page.keyboard.press("Escape");

    // the chat on a phone
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/chat/${bot}`);
    await expect(page.locator(".err-card")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/i18n-en-phone-chat.png` });

    // back to Chinese
    await page.setViewportSize({ width: 1440, height: 900 });
    await chooseLanguage(page, "繁體中文");
    await expect(page.locator("html")).toHaveAttribute("lang", "zh-Hant");
    await page.goto(`/#/chat/${bot}`);
    await expect(page.getByLabel("訊息", { exact: true })).toBeVisible();
    await expect(page.locator(".err-card")).toContainText("連不上");
  } finally {
    await svc.stop();
  }
});

import { expect, type Page, test } from "@playwright/test";
import { login, PASSWORD, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** 登入、卡片、聯絡資訊: add each, reveal with the password, import, and what a Bot may see. */

test.describe.configure({ mode: "serial" });

const PW = "Hunter2-e2e-pass";
const TOTP = "GEZDGNBVGY3TQOJQ";
const CARD = "4242 4242 4242 4242";

async function openAdd(page: Page, kind: string) {
  await page.getByRole("button", { name: "新增", exact: true }).click();
  const dlg = page.getByRole("dialog", { name: "新增秘密" });
  await dlg
    .getByRole("radio", { name: kind, exact: true })
    .check({ force: true });
  return dlg;
}

// FR-sec-7
test("add_a_login_a_card_and_a_contact", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");

  const dlg = await openAdd(page, "登入");
  await dlg.getByLabel("名稱", { exact: true }).fill("threads");
  await dlg
    .getByRole("textbox", { name: "網站 1" })
    .fill("https://threads.net");
  await dlg.getByRole("button", { name: "加一個網站" }).click();
  await dlg
    .getByRole("textbox", { name: "網站 2" })
    .fill("https://threads.com");
  await dlg.getByLabel("帳號").fill("me@example.com");
  await dlg.getByLabel("密碼", { exact: true }).fill(PW);
  await dlg.getByLabel("兩步驟驗證金鑰").fill(TOTP);
  await dlg.getByLabel("提示", { exact: true }).fill("發 Threads 用這個帳號");
  await page.screenshot({ path: `${SCREENS}/secrets-login.png` });
  await dlg.getByRole("button", { name: "新增", exact: true }).click();
  await expect(dlg).toHaveCount(0);
  const row = page.locator(".secret-row", { hasText: "threads" });
  await expect(row).toContainText("me@example.com");
  await expect(row).toContainText("threads.net");
  await expect(page.locator("body")).not.toContainText(PW);

  // A card: a number that fails the Luhn check is refused before anything is sent.
  const card = await openAdd(page, "卡片");
  await card.getByLabel("名稱", { exact: true }).fill("主要信用卡");
  await card.getByLabel("卡號").fill("4242 4242 4242 4241");
  await card.getByLabel("有效期限").fill("12/29");
  await expect(card.locator(".error")).toContainText("卡號沒有通過檢查");
  await expect(
    card.getByRole("button", { name: "新增", exact: true }),
  ).toBeDisabled();
  await card.getByLabel("卡號").fill(CARD);
  await card.getByLabel("安全碼").fill("987");
  await card.getByLabel("持卡人").fill("WANG DA MING");
  await card.getByLabel("帳單地址").fill("台北市信義區 1 號");
  await page.screenshot({ path: `${SCREENS}/secrets-card.png` });
  await card.getByRole("button", { name: "新增", exact: true }).click();
  await expect(card).toHaveCount(0);
  const cardRow = page.locator(".secret-row", { hasText: "主要信用卡" });
  await expect(cardRow).toContainText("Visa •••• 4242");
  await expect(cardRow).toContainText("12/29");
  await expect(page.locator("body")).not.toContainText("4242 4242 4242 4242");

  const contact = await openAdd(page, "聯絡資訊");
  await contact.getByLabel("名稱", { exact: true }).fill("我的聯絡資料");
  await contact.getByLabel("姓名").fill("王大明");
  await contact.getByLabel("地址").fill("台北市信義區 1 號");
  await contact.getByLabel("電話").fill("0912-345-678");
  await contact.getByLabel("電子郵件").fill("daming@example.com");
  await page.screenshot({ path: `${SCREENS}/secrets-contact.png` });
  await contact.getByRole("button", { name: "新增", exact: true }).click();
  await expect(contact).toHaveCount(0);

  // The list and the API never hold a value; tabs and search narrow it.
  const text = await (await context.request.get("/api/secrets")).text();
  for (const never of [
    PW,
    TOTP,
    "4242424242424242",
    '"987"',
    "daming@example.com",
  ])
    expect(text).not.toContain(never);
  await page
    .getByRole("radio", { name: "卡片", exact: true })
    .check({ force: true });
  await expect(page.locator(".secret-row")).toHaveCount(1);
  await page
    .getByRole("radio", { name: "全部", exact: true })
    .check({ force: true });
  await page.getByLabel("搜尋秘密").fill("4242");
  await expect(page.locator(".secret-row")).toHaveCount(1);
  await page.getByLabel("搜尋秘密").fill("");

  // A card's number is locked once saved; the rest can change.
  await cardRow.getByRole("button", { name: "修改 主要信用卡" }).click();
  const edit = page.getByRole("dialog", { name: "修改秘密" });
  await expect(edit.getByLabel("卡號")).toBeDisabled();
  await expect(edit).toContainText("要換卡號，請刪掉重新加");
  await edit.getByLabel("持卡人").fill("WANG DA MING 2");
  await edit.getByRole("button", { name: "儲存" }).click();
  await expect(edit).toHaveCount(0);
});

// FR-sec-19
test("values_are_dots_and_need_the_login_password", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");
  const row = page.locator(".secret-row", { hasText: "threads" });
  await expect(row).not.toContainText(PW);
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "顯示 threads 的內容" }).click();
  const dlg = page.getByRole("dialog", { name: "threads 的內容" });
  await expect(dlg).not.toContainText(PW);
  await dlg.getByLabel("登入密碼").fill("not-the-password");
  await dlg.getByRole("button", { name: "顯示", exact: true }).click();
  await expect(dlg.getByRole("alert")).toContainText("密碼不對");
  await expect(dlg).not.toContainText(PW);
  await dlg.getByLabel("登入密碼").fill(PASSWORD);
  await dlg.getByRole("button", { name: "顯示", exact: true }).click();
  await expect(dlg).toContainText(PW);
  await expect(dlg).toContainText("me@example.com");
  await expect(dlg.locator(".secret-code")).toHaveText(/^\d{6}$/);
  await page.screenshot({ path: `${SCREENS}/secrets-reveal.png` });
  await dlg.getByRole("button", { name: "取消" }).click();
  await expect(dlg).toHaveCount(0);
});

// FR-sec-21
test("csv_import_lists_each_line_then_adds", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");
  await page.getByRole("button", { name: "匯入 CSV" }).click();
  const dlg = page.getByRole("dialog", { name: "匯入 CSV" });
  const csv = [
    "name,url,username,password,note",
    "導入帳號,https://import.example,dan,gh-pass-1,",
    "沒有密碼,https://example.org,dan,,",
    "threads,https://threads.net,me@example.com,again,",
  ].join("\n");
  await dlg.getByLabel("選擇 CSV 檔").setInputFiles({
    name: "chrome.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(csv),
  });
  const rows = dlg.locator(".import-rows li");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText("可以匯入");
  await expect(rows.nth(1)).toContainText("有錯誤：密碼不能留空");
  await expect(rows.nth(2)).toContainText("已經有了");
  await dlg.getByRole("button", { name: "匯入 1 筆" }).click();
  await expect(dlg).toHaveCount(0);
  await expect(
    page.locator(".secret-row", { hasText: "導入帳號" }),
  ).toContainText("dan");
});

// FR-sec-10
test("vault_list_shows_a_bot_only_the_safe_fields", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return {
        call: [{ name: "vault_list", args: {} }],
        say: "我看一下有哪些帳號。",
      };
    return { say: "看完了。" };
  });
  const bot = await loopBot(context, "秘密Bot", svc, {
    "bot.permission_mode": "allow_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill("有哪些帳號");
  await page.getByLabel("訊息").press("Enter");
  await expect(page.locator(".reply .text").last()).toContainText("看完了");
  expect(svc.seen[0]?.tools).toContain("vault_list");
  const out = svc.seen[1]?.toolOut ?? "";
  for (const want of [
    "threads",
    "threads.net",
    "me@example.com",
    "發 Threads 用這個帳號",
    "visa",
    "4242",
    "12/29",
  ])
    expect(out, want).toContain(want);
  for (const never of [
    PW,
    TOTP,
    "4242424242424242",
    "987",
    "WANG DA MING",
    "0912",
    "daming@example.com",
  ])
    expect(out, never).not.toContain(never);
  await svc.stop();
  // leave the shared server as it was found
  const list = (await (await context.request.get("/api/secrets")).json()) as {
    secrets: { id: number; used_by: string[] }[];
  };
  for (const x of list.secrets)
    if (x.used_by.length === 0)
      await context.request.delete(`/api/secrets/${x.id}`);
});

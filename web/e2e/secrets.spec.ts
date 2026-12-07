import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** 管理 › 安全 › 秘密: add, edit, delete; the value never comes back; the recovery key. */

test.describe.configure({ mode: "serial" });

const VALUE = "ghp_e2e_canary_0123456789";

test("secret_add_edit_delete_and_value_never_returned", async ({
  page,
  context,
}) => {
  await login(context);
  await page.goto("/#/manage/security");
  await expect(page.getByRole("heading", { name: "秘密" })).toBeVisible();

  await page.getByRole("button", { name: "新增", exact: true }).click();
  const dlg = page.getByRole("dialog", { name: "新增秘密" });
  await dlg.getByLabel("名稱").fill("github");
  await dlg.getByLabel("變數").fill("GITHUB_TOKEN");
  const valueInput = dlg.getByLabel("值", { exact: true });
  await valueInput.fill(VALUE);
  await expect(valueInput).toHaveAttribute("type", "password");
  await dlg.getByLabel("提示", { exact: true }).fill("gh 指令用");
  await page.screenshot({ path: `${SCREENS}/secrets-add.png` });
  await dlg.getByRole("button", { name: "新增", exact: true }).click();
  await expect(dlg).toHaveCount(0);

  const row = page.locator(".secret-row", { hasText: "github" });
  await expect(row).toContainText("GITHUB_TOKEN");
  await expect(row).toContainText("還沒用過");
  await expect(row).toContainText("沒有 Bot 可以用");
  // Nothing on the page or in the API shows the value.
  await expect(page.locator("body")).not.toContainText(VALUE);
  const api = await context.request.get("/api/secrets");
  expect(await api.text()).not.toContain(VALUE);

  // Edit: the value field starts empty; the name changes, the value is kept.
  await row.getByRole("button", { name: "修改 github" }).click();
  const edit = page.getByRole("dialog", { name: "修改秘密" });
  await expect(edit.getByLabel("值", { exact: true })).toHaveValue("");
  await edit.getByLabel("名稱").fill("github-ci");
  await edit.getByRole("button", { name: "儲存" }).click();
  await expect(
    page.locator(".secret-row", { hasText: "github-ci" }),
  ).toBeVisible();
  expect(
    await (await context.request.get("/api/secrets")).text(),
  ).not.toContain(VALUE);

  // Delete asks first.
  const renamed = page.locator(".secret-row", { hasText: "github-ci" });
  await renamed.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "刪除 github-ci" }).click();
  const ask = page.getByRole("dialog", { name: "刪除秘密" });
  await ask.getByRole("button", { name: "取消" }).click();
  await expect(renamed).toBeVisible();
  await renamed.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "刪除 github-ci" }).click();
  await ask.getByRole("button", { name: "刪除", exact: true }).click();
  await expect(renamed).toHaveCount(0);
});

test("secrets_list_screenshots", async ({ page, context }) => {
  await login(context);
  try {
    for (const [name, env] of [
      ["github", "GITHUB_TOKEN"],
      ["部署", "DEPLOY_KEY"],
    ]) {
      const r = await context.request.post("/api/secrets", {
        data: {
          kind: "command_key",
          name,
          env_name: env,
          hint: "給指令用",
          bots: [],
          value: `${VALUE}-${name}`,
        },
      });
      expect(r.ok()).toBeTruthy();
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/manage/security");
    await expect(
      page.locator(".secret-row", { hasText: "部署" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/secrets-list.png` });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({
      path: `${SCREENS}/secrets-phone.png`,
      fullPage: true,
    });
    // a tab and a search narrow the list
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByLabel("搜尋秘密").fill("部署");
    await expect(page.locator(".secret-row")).toHaveCount(1);
    await page.getByRole("radio", { name: "服務金鑰" }).check({ force: true });
    await expect(page.locator(".secret-row", { hasText: "部署" })).toHaveCount(
      0,
    );
  } finally {
    const list = (await (await context.request.get("/api/secrets")).json()) as {
      secrets: { id: number; used_by: string[] }[];
    };
    for (const s of list.secrets)
      if (s.used_by.length === 0)
        await context.request.delete(`/api/secrets/${s.id}`);
  }
});

test("recovery_key_first_time_then_password", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");
  const card = page.locator(".ui-section", { hasText: "還原金鑰" });
  await expect(card).toBeVisible();
  const first = card.getByRole("button", { name: "顯示還原金鑰" });
  if (await first.isVisible()) {
    await first.click();
    await expect(card.locator(".recovery-words li")).toHaveCount(24);
    await card.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/secrets-recovery.png` });
    await card.getByRole("button", { name: "我已經存好了" }).click();
  }
  // After that the words need the login password again.
  await expect(card.locator(".recovery-words")).toHaveCount(0);
  await card.getByRole("button", { name: "輸入密碼再看一次" }).click();
  await card.getByLabel("登入密碼").fill("wrong-password-1");
  await card.getByRole("button", { name: "顯示", exact: true }).click();
  await expect(card.getByRole("alert")).toContainText("密碼不對");
  await card.getByLabel("登入密碼").fill("e2e-password-123");
  await card.getByRole("button", { name: "顯示", exact: true }).click();
  await expect(card.locator(".recovery-words li")).toHaveCount(24);
  // Typing wrong words into the restore box changes nothing and says why.
  await card.getByText("換電腦或鑰匙圈壞了").click();
  await card.getByLabel("24 個還原字").fill("abandon abandon abandon");
  await card.getByRole("button", { name: "解鎖", exact: true }).click();
  await expect(page.getByText(/還原金鑰不對/)).toBeVisible();
});

// #671: 管理 › 安全 › 網路搜尋: the Exa key behind web search, set here for every Bot
test("web_search_key_is_set_from_its_own_card", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");
  const card = page.getByRole("region", { name: "網路搜尋" });
  await expect(card).toBeVisible();
  await expect(
    card.getByRole("link", { name: "取得 Exa 金鑰" }),
  ).toHaveAttribute("href", "https://dashboard.exa.ai/api-keys");
  await page.screenshot({ path: `${SCREENS}/search-key-empty.png` });
  try {
    await card.getByLabel("Exa 金鑰").fill(`${VALUE}-exa`);
    await card.getByRole("button", { name: "儲存" }).click();
    await expect(card.getByText("已設定")).toBeVisible();
    // the same command key shows in the secrets list
    await expect(
      page.locator(".secret-row", { hasText: "EXA_API_KEY" }),
    ).toBeVisible();
    await expect(page.locator("body")).not.toContainText(`${VALUE}-exa`);
    await page.screenshot({ path: `${SCREENS}/search-key-set.png` });
  } finally {
    const list = (await (await context.request.get("/api/secrets")).json()) as {
      secrets: { id: number; name: string }[];
    };
    for (const s of list.secrets.filter((s) => s.name === "EXA_API_KEY"))
      await context.request.delete(`/api/secrets/${s.id}`);
  }
});

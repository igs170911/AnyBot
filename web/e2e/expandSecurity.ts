import { expect, type Page } from "@playwright/test";
import { expand } from "./expandHelpers";
import type { login } from "./helpers";
import { PASSWORD, settingsTab } from "./helpers";

/** 全部展開 for 管理 › 安全: the add dialog of every kind, reveal, import and delete. */

type Context = Parameters<typeof login>[0];

const kindRadio = (page: Page, name: string) =>
  page
    .getByRole("dialog", { name: "新增秘密" })
    .getByRole("radio", { name, exact: true });

export async function securityCases(page: Page, context: Context, tag: string) {
  const made = await context.request.post("/api/secrets", {
    data: {
      kind: "command_key",
      name: `展開${tag}`,
      env_name: "EXPAND_TOKEN",
      hint: "",
      bots: [],
      value: `expand-value-${tag}`,
    },
  });
  const { secret } = (await made.json()) as { secret: { id: number } };
  const made2 = await context.request.post("/api/secrets", {
    data: {
      kind: "login",
      name: `登入${tag}`,
      fields: {
        sites: ["https://expand.example"],
        username: "me",
        password: "pw-expand-1",
      },
    },
  });
  const { secret: loginRow } = (await made2.json()) as {
    secret: { id: number };
  };
  await page.goto("/#/manage/security");
  const add = page.getByRole("button", { name: "新增", exact: true });
  await expand(page, `${tag}-secrets-add-button`, add);
  await add.click();
  const dlg = page.getByRole("dialog", { name: "新增秘密" });
  await expand(page, `${tag}-secret-dialog`, dlg);
  for (const kind of ["登入", "卡片", "聯絡資訊"]) {
    await kindRadio(page, kind).check({ force: true });
    await expand(page, `${tag}-secret-dialog-${kind}`, dlg);
  }
  await dlg.getByRole("button", { name: "取消" }).click();
  await expect(dlg).toHaveCount(0);

  await page
    .locator(".ui-list-row", { hasText: `登入${tag}` })
    .getByRole("button", { name: "更多" })
    .click();
  await page.getByRole("menuitem", { name: `顯示 登入${tag} 的內容` }).click();
  const reveal = page.getByRole("dialog", { name: `登入${tag} 的內容` });
  await expand(page, `${tag}-secret-reveal-dialog`, reveal);
  await reveal.getByLabel("登入密碼").fill(PASSWORD);
  await reveal.getByRole("button", { name: "顯示", exact: true }).click();
  await expect(reveal).toContainText("pw-expand-1");
  await expand(page, `${tag}-secret-revealed`, reveal);
  await reveal.getByRole("button", { name: "取消" }).click();

  await page.getByRole("button", { name: "匯入 CSV" }).click();
  await expand(
    page,
    `${tag}-secret-import-dialog`,
    page.getByRole("dialog", { name: "匯入 CSV" }),
  );
  await page
    .getByRole("dialog", { name: "匯入 CSV" })
    .getByRole("button", { name: "取消" })
    .click();

  // the browser page: add a profile and give it to Bots
  await settingsTab(page, "瀏覽器");
  const addProfile = page.getByRole("button", { name: "新增設定檔" });
  await addProfile.click();
  const newProfile = page.getByRole("dialog", { name: "新增設定檔" });
  await expand(page, `${tag}-browser-new-profile`, newProfile);
  await newProfile.getByLabel("設定檔名稱").fill(`展開${tag}`);
  await newProfile.getByRole("button", { name: "新增", exact: true }).click();
  await expect(newProfile).toHaveCount(0);
  await page.getByRole("button", { name: "指定給 Bot" }).last().click();
  await expand(
    page,
    `${tag}-browser-assign-dialog`,
    page.getByRole("dialog", { name: /給哪些 Bot 用/ }),
  );
  await page
    .getByRole("dialog", { name: /給哪些 Bot 用/ })
    .getByRole("button", { name: "取消" })
    .click();

  await settingsTab(page, "秘密");
  // the post log's Bot filter
  // on a phone the filters fold behind 「篩選」
  const fold = page.getByRole("button", { name: "篩選" });
  if (await fold.isVisible()) await fold.click();
  const botFilter = page.getByRole("button", { name: "Bot", exact: true });
  await botFilter.click();
  await expand(
    page,
    `${tag}-post-log-bot-filter`,
    page.getByRole("listbox"),
    botFilter,
  );
  await page.keyboard.press("Escape");

  await page
    .locator(".ui-list-row", { hasText: `展開${tag}` })
    .getByRole("button", { name: "更多" })
    .click();
  await page.getByRole("menuitem", { name: `刪除 展開${tag}` }).click();
  const ask = page.getByRole("dialog", { name: "刪除秘密" });
  await expand(page, `${tag}-secret-delete-dialog`, ask);
  await ask.getByRole("button", { name: "取消" }).click();
  await context.request.delete(`/api/secrets/${secret.id}`);
  await context.request.delete(`/api/secrets/${loginRow.id}`);
}

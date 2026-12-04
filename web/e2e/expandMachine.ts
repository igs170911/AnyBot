import { expect, type Page } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";

/** The machine page's dialogs and the menu above the input box stay in the window and off their openers. */
export async function machineExpandCases(page: Page, tag: string, bot: number) {
  await page.goto("/#/manage/machines");
  const add = page.getByRole("button", { name: "加一台" });
  await expand(page, `${tag}-machines-add-button`, add);
  await add.click();
  const dlg = page.getByRole("dialog", { name: "加一台機器" });
  await expand(page, `${tag}-add-machine-dialog`, dlg);
  await dlg.getByRole("button", { name: "完成" }).click();
  await expect(dlg).toBeHidden();

  const row = page.locator(".ui-list-row", { hasText: "手腳" });
  await row.getByRole("button", { name: "改名和別名" }).click();
  await expand(
    page,
    `${tag}-edit-machine-dialog`,
    page.getByRole("dialog", { name: "改名和別名" }),
  );
  await page.keyboard.press("Escape");
  await row.getByRole("button", { name: "更多" }).click();
  await expand(page, `${tag}-machine-row-menu`, menu(page));
  await dismiss(page, menu(page));

  await page.goto(`/#/chat/${bot}`);
  const bar = page.getByRole("button", { name: /^在 .* 上$/ });
  await expect(bar).toBeVisible();
  await bar.click();
  await expand(page, `${tag}-machine-bar-menu`, menu(page), bar);
  await dismiss(page, menu(page));
}

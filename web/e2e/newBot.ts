import { expect, type Page } from "@playwright/test";

/** Makes a Bot with the page's own 「新 Bot」 and ends on its settings page. */
export async function newBotByHand(page: Page, template: string, name: string) {
  await page.goto("/#/manage/bot");
  await page.getByRole("button", { name: "新 Bot" }).click();
  const dialog = page.getByRole("dialog", { name: "新增" });
  await dialog.getByRole("button", { name: template }).click();
  const box = dialog.getByLabel("名字", { exact: true });
  // the box fills its row (it was once as narrow as one letter)
  expect((await box.boundingBox())?.width ?? 0).toBeGreaterThan(200);
  await box.fill(name);
  await dialog.getByRole("button", { name: "開始聊天" }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+/);
  const id = /#\/chat\/(\d+)/.exec(page.url())?.[1];
  await page.goto(`/#/manage/bot/${id}`);
  await expect(page.getByLabel("名字", { exact: true })).toHaveValue(name);
}

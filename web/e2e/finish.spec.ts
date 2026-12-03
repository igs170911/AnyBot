import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

const sizes = [
  ["1440", { width: 1440, height: 900 }],
  ["390", { width: 390, height: 844 }],
] as const;

async function addService(page: Page, name: string) {
  const res = await page.context().request.post("/api/providers", {
    data: { name, protocol: "openai", base_url: "http://127.0.0.1:9/v1" },
  });
  expect(res.ok()).toBeTruthy();
}

test("add_service_dialog_and_delete_with_undo", async ({ page, context }) => {
  test.setTimeout(90_000);
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/models");
  await page.getByRole("button", { name: "加服務" }).click();
  const dialog = page.getByRole("dialog", { name: "加服務" });
  await expect(dialog.getByRole("button", { name: "取消" })).toBeVisible();
  // the segments stay on one line (scroll sideways when they do not fit)
  for (const label of await dialog.locator(".seg label").all()) {
    expect((await label.boundingBox())?.height ?? 0).toBeLessThan(40);
  }
  const name = dialog.getByLabel("名稱", { exact: true });
  expect(
    ((await name.boundingBox())?.width ?? 0) /
      ((await dialog.boundingBox())?.width ?? 1),
  ).toBeGreaterThan(0.8);
  await page.screenshot({ path: `${SCREENS}/finish-add-service-1440.png` });
  await dialog.getByLabel("外接 Agent").check({ force: true });
  await expect(
    dialog.getByRole("button", { name: "加入並測試" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/finish-add-agent-1440.png` });
  await dialog.getByRole("button", { name: "取消" }).click();
  await expect(dialog).toBeHidden();

  await addService(page, "Doomed svc");
  await page.reload();
  const row = page.locator(".ui-list-row", { hasText: "Doomed svc" });
  await row.locator(".ui-list-text").click();
  await row.getByRole("button", { name: "更多" }).click();
  await page.getByRole("menuitem", { name: "刪除" }).click();
  const ask = page.getByRole("dialog", { name: "刪除" });
  await expect(ask).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/finish-delete-service-1440.png` });
  await ask.getByRole("button", { name: "刪除" }).click();
  await expect(row).toHaveCount(0);
  await page.getByRole("button", { name: "復原" }).click();
  await expect(
    page.locator(".ui-list-row", { hasText: "Doomed svc" }),
  ).toHaveCount(1);
});

test("security_page_segments_stay_on_one_line_on_a_phone", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/manage/security");
  await expect(page.locator(".seg").first()).toBeVisible();
  for (const label of await page.locator(".seg label").all()) {
    const box = await label.boundingBox();
    // one line of text is well under 40px; a broken label is two lines
    expect(box?.height ?? 0).toBeLessThan(40);
  }
  await page.screenshot({ path: `${SCREENS}/finish-security-390.png` });
});

for (const [tag, size] of sizes) {
  test(`face_editor_screens_${tag}`, async ({ page, context }) => {
    test.setTimeout(90_000);
    await login(context);
    await page.setViewportSize(size);
    await page.goto("/#/manage/bot");
    await page.getByRole("button", { name: "新 Bot" }).click();
    await page.getByRole("button", { name: "空白" }).click();
    await page.getByLabel("名字", { exact: true }).fill(`Face${tag}`);
    await page.getByRole("button", { name: "建立" }).click();
    await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
    await page.getByRole("button", { name: "捏臉" }).click();
    const editor = page.getByRole("dialog", { name: "捏臉" });
    await expect(editor).toBeVisible();
    await editor.getByRole("tab", { name: "顏色" }).click();
    await page.screenshot({ path: `${SCREENS}/finish-face-${tag}.png` });
  });
}

test("command_secret_dialog_is_stacked", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/security");
  await page.getByRole("button", { name: "新增", exact: true }).click();
  const dlg = page.getByRole("dialog", { name: "新增秘密" });
  await dlg
    .getByRole("radio", { name: "指令密鑰", exact: true })
    .check({ force: true });
  const name = dlg.getByLabel("名稱", { exact: true });
  await expect(name).toBeVisible();
  // the field fills the dialog: its width is most of the dialog's
  const [f, d] = await Promise.all([name.boundingBox(), dlg.boundingBox()]);
  expect((f?.width ?? 0) / (d?.width ?? 1)).toBeGreaterThan(0.8);
  // the value field fills the row and 顯示 stays a small button beside it
  const value = dlg.getByLabel("值", { exact: true });
  const show = dlg.getByRole("button", { name: "顯示" });
  const [v, b] = await Promise.all([value.boundingBox(), show.boundingBox()]);
  expect(v?.width ?? 0).toBeGreaterThan(300);
  expect(b?.width ?? 999).toBeLessThan(100);
  await page.screenshot({ path: `${SCREENS}/finish-secret-command-1440.png` });
});

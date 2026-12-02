import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

test("palette_jump_to_bot_thread_and_settings", async ({ page, context }) => {
  const svc = await fakeService({ say: "好的" });
  try {
    await login(context);
    const kf = await makeBot(context, "客服小幫手甲", [svc]);
    const other = await makeBot(context, "撰稿員乙", [svc]);
    const t = await context.request.post(`/api/bots/${other}/threads`, {
      data: {},
    });
    const thread = (await t.json()) as { id: number };
    await context.request.put(`/api/threads/${thread.id}`, {
      data: { title: "客訴回覆範本" },
    });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${kf}`);
    await expect(page.getByLabel("訊息")).toBeVisible();

    // empty: recent Bots first
    await page.keyboard.press("Control+k");
    const pal = page.getByRole("dialog", { name: "快速跳轉" });
    await expect(pal).toBeVisible();
    await expect(pal.getByText("Bot", { exact: true })).toBeVisible();
    await expect(pal.getByText("隨時叫出")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/palette-empty.png` });

    // typing filters across the three groups
    await pal.getByRole("combobox").fill("客");
    await expect(
      pal.getByRole("option", { name: /客服小幫手甲/ }).first(),
    ).toBeVisible();
    await expect(
      pal.getByRole("option", { name: /客訴回覆範本/ }),
    ).toBeVisible();
    await expect(
      pal.getByRole("option", { name: /客服小幫手甲的設定/ }),
    ).toBeVisible();
    await expect(pal.getByRole("option", { name: /撰稿員乙$/ })).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/palette-query.png` });

    // Enter opens the highlighted Bot; Esc closes
    await pal.getByRole("combobox").fill("撰稿");
    await page.keyboard.press("Enter");
    await expect(pal).toHaveCount(0);
    await expect(page).toHaveURL(new RegExp(`#/chat/${other}(/\\d+)?$`));

    // conversation by title (arrow down past the Bot)
    await page.keyboard.press("Control+k");
    await pal.getByRole("combobox").fill("客訴");
    await page.getByRole("option", { name: /客訴回覆範本/ }).click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${other}/${thread.id}$`));

    // settings with the keyboard
    await page.keyboard.press("Control+k");
    await pal.getByRole("combobox").fill("撰稿員乙的設定");
    await expect(
      pal.getByRole("option", { name: "撰稿員乙的設定" }),
    ).toBeVisible();
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(new RegExp(`#/manage/bot/${other}$`));

    await page.keyboard.press("Control+k");
    await expect(pal).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(pal).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("palette_fits_phone", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/");
  await expect(page.getByRole("heading", { name: "AnyBot" })).toBeVisible();
  await page.keyboard.press("Control+k");
  const pal = page.getByRole("dialog", { name: "快速跳轉" });
  await expect(pal).toBeVisible();
  const box = await pal.boundingBox();
  expect(box?.x ?? 0).toBeGreaterThanOrEqual(0);
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(390);
  await page.screenshot({ path: `${SCREENS}/palette-phone.png` });
});

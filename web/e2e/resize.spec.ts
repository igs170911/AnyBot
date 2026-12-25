import { expect, type Locator, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** The Bot list and the drawers drag wider or narrower, and this device keeps the widths (#702). */

const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

const railLine = (page: Page) =>
  page.getByRole("separator", { name: "拖動調整 Bot 清單寬度" });
const drawerLine = (page: Page) =>
  page.getByRole("separator", { name: "拖動調整側欄寬度" });
const rail = (page: Page) => page.locator("nav.rail-bots");
const botDrawer = (page: Page) =>
  page.getByRole("dialog", { name: "Bot 設定" });

async function width(el: Locator): Promise<number> {
  const box = await el.boundingBox();
  return Math.round(box?.width ?? 0);
}

/** Press on the middle of a splitter and move it `dx` pixels sideways. */
async function drag(page: Page, line: Locator, dx: number) {
  // waits until it stands still: a drawer slides in
  await line.hover();
  const box = await line.boundingBox();
  if (!box) throw new Error("no splitter");
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx / 2, y, { steps: 4 });
  await page.mouse.move(x + dx, y, { steps: 4 });
  await page.mouse.up();
}

async function bots(page: Page) {
  const made: number[] = [];
  for (const [name, pinned] of [
    ["寬窄主角", true],
    ["寬窄同事", true],
    ["寬窄文案", false],
  ] as const) {
    const r = await page.context().request.post("/api/bots", {
      data: { name },
    });
    const { id } = (await r.json()) as { id: number };
    if (pinned)
      await page
        .context()
        .request.put(`/api/bots/${id}`, { data: { pinned: true } });
    made.push(id);
  }
  return made;
}

test("the_bot_list_and_the_drawers_resize_and_are_kept", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  const made = await bots(page);
  try {
    await page.goto(`/#/chat/${made[0]}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await expect(rail(page)).toBeVisible();
    expect(await width(rail(page))).toBe(236);
    await page.screenshot({ path: `${SCREENS}/resize-default.png` });

    // the Bot list: dragged to its narrowest it shows only faces
    await expect(railLine(page)).toHaveAttribute("aria-valuemin", "64");
    await drag(page, railLine(page), -400);
    expect(await width(rail(page))).toBe(64);
    await expect(rail(page)).toHaveClass(/compact/);
    await expect(rail(page).getByText("寬窄文案")).toBeHidden();
    await expect(
      rail(page).getByRole("link", { name: "寬窄主角" }),
    ).toHaveAttribute("title", "寬窄主角");
    // nothing sticks out of the narrow list sideways
    const scroll = rail(page).locator(".rail-scroll");
    expect(
      await scroll.evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
    ).toBe(true);
    await page.mouse.move(700, 450);
    await page.screenshot({ path: `${SCREENS}/resize-left-min.png` });

    // a drawer at the right: dragged left it grows, up to leaving the chat 420px
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    await expect(botDrawer(page)).toBeVisible();
    expect(await width(botDrawer(page))).toBe(440);
    await drag(page, drawerLine(page), -300);
    expect(await width(botDrawer(page))).toBe(740);
    await drag(page, drawerLine(page), -2000);
    expect(await width(botDrawer(page))).toBe(1440 - 64 - 420);
    await drag(page, drawerLine(page), 216);
    expect(await width(botDrawer(page))).toBe(740);
    await page.mouse.move(300, 450);
    await page.screenshot({ path: `${SCREENS}/resize-right-wide.png` });
    // the arrow keys move the line 16px
    await drawerLine(page).focus();
    await page.keyboard.press("ArrowLeft");
    expect(await width(botDrawer(page))).toBe(756);
    await page.keyboard.press("ArrowRight");
    expect(await width(botDrawer(page))).toBe(740);

    // this device keeps both after a reload
    await page.reload();
    await expect(rail(page)).toBeVisible();
    expect(await width(rail(page))).toBe(64);
    await expect(rail(page)).toHaveClass(/compact/);
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    expect(await width(botDrawer(page))).toBe(740);

    // a double click puts each default back
    await drawerLine(page).dblclick();
    expect(await width(botDrawer(page))).toBe(440);
    await page.keyboard.press("Escape");
    await expect(botDrawer(page)).toBeHidden();
    await railLine(page).dblclick();
    expect(await width(rail(page))).toBe(236);
    await expect(rail(page)).not.toHaveClass(/compact/);
  } finally {
    for (const id of made) await context.request.delete(`/api/bots/${id}`);
  }
});

test("a_wide_drawer_keeps_its_own_width", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/design");
  await page.getByRole("button", { name: "打開寬抽屜" }).click();
  const drawer = page.locator(".ui-drawer[data-size=wide]");
  await expect(drawer).toBeVisible();
  // at most 60% of the window, and the chat keeps its 420px
  expect(await width(drawer)).toBe(784);
  await drag(page, drawerLine(page), 300);
  expect(await width(drawer)).toBe(484);
  // the ordinary drawers keep theirs
  await drawer.getByRole("button", { name: "關閉" }).click();
  await page.getByRole("button", { name: "打開抽屜" }).click();
  const plain = page.locator(".ui-drawer:not([data-size])");
  expect(await width(plain)).toBe(440);
  await plain.getByRole("button", { name: "關閉" }).click();
  await page.reload();
  await page.getByRole("button", { name: "打開寬抽屜" }).click();
  expect(await width(drawer)).toBe(484);
  await drawerLine(page).dblclick();
  expect(await width(drawer)).toBe(784);
});

test("a_phone_has_no_splitter", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(PHONE);
  const made = await bots(page);
  try {
    await page.goto(`/#/chat/${made[0]}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page.getByRole("button", { name: "Bot 設定", exact: true }).click();
    await expect(botDrawer(page)).toBeVisible();
    await expect(page.locator(".ui-splitter")).toHaveCount(0);
    expect(await width(botDrawer(page))).toBe(390);
  } finally {
    for (const id of made) await context.request.delete(`/api/bots/${id}`);
  }
});

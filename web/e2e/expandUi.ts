import { expect, type Page } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";
import { SCREENS } from "./helpers";

/** `#/design`: the shared Select list and the row's ⋯ menu stay in the window and off their buttons. */
export async function designPopoverCases(page: Page, tag: string) {
  await page.goto("/#/design");
  const pick = page.getByRole("button", { name: "挑一個", exact: true });
  // on a phone the filter's selects fold behind 篩選
  const fold = page.getByRole("button", { name: "篩選", exact: true });
  // the sheet page loads on demand: wait until it shows either the fold or the picker
  await fold.or(pick).first().waitFor();
  if (await fold.isVisible()) await fold.click();
  await pick.scrollIntoViewIfNeeded();
  await pick.click();
  const list = page.getByRole("listbox", { name: "挑一個" });
  await expand(page, `${tag}-ui-select`, list, pick);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(list).toHaveCount(0);
  await expect(pick).toContainText("選項二");

  const more = page.getByRole("button", { name: "更多" }).first();
  await more.scrollIntoViewIfNeeded();
  await more.click();
  await expand(page, `${tag}-ui-row-menu`, menu(page), more);
  await dismiss(page, menu(page));

  // the Select with a search box: its list heads with the box and stays in the window
  const zone = page.getByRole("button", { name: "挑一個（可以打字篩選）" });
  await zone.scrollIntoViewIfNeeded();
  await zone.click();
  const zoneList = page.getByRole("listbox", {
    name: "挑一個（可以打字篩選）",
  });
  await expand(page, `${tag}-ui-select-search`, zoneList, zone);
  await dismiss(page, zoneList);

  // the notify dialog sample
  const notify = page
    .locator("main")
    .getByRole("button", { name: "通知", exact: true });
  await notify.scrollIntoViewIfNeeded();
  await notify.click();
  await expand(
    page,
    `${tag}-ui-notify-dialog`,
    page.getByRole("dialog", { name: "通知" }),
  );
  const nd = page.getByRole("dialog", { name: "通知" });
  await nd.getByRole("button", { name: "關閉" }).click();
  await expect(nd).toHaveCount(0);
}

/** The memory map's settings: a popover off the button at the end of the search row. */
export async function memoryMapCases(page: Page, tag: string) {
  await page.goto("/#/memory/map");
  const open = page.getByRole("button", { name: "顯示設定" });
  await open.click();
  const box = page.getByRole("dialog", { name: "顯示設定" });
  await expand(page, `${tag}-memory-map-settings`, box, open);
  await dismiss(page, box);
}

/** `#/design`: the wide drawer is about 60% wide on a desktop, covers a phone, and covers the window when made bigger. */
export async function wideDrawerCases(page: Page, tag: string) {
  await page.goto("/#/design");
  const open = page.getByRole("button", { name: "打開寬抽屜" });
  const fold = page.getByRole("button", { name: "篩選", exact: true });
  await fold.or(open).first().waitFor();
  await open.scrollIntoViewIfNeeded();
  await open.click();
  const drawer = page.locator(".ui-drawer");
  await expect(drawer).toBeVisible();
  const view = page.viewportSize();
  const box = await drawer.boundingBox();
  if (!box || !view) throw new Error("wide drawer: nothing to measure");
  expect(box.x, "drawer left").toBeGreaterThanOrEqual(0);
  expect(box.x + box.width, "drawer right").toBeLessThanOrEqual(view.width);
  if (view.width > 720) {
    // about 60% of the window (the page beside it is checked in screen-live.spec.ts)
    expect(box.width, "desktop width").toBeLessThanOrEqual(view.width * 0.61);
  } else {
    expect(box.width, "phone width").toBeGreaterThanOrEqual(view.width - 1);
  }
  await page.screenshot({
    path: `${SCREENS}/expand-${tag}-ui-wide-drawer.png`,
  });
  const bigger = drawer.getByRole("button", { name: "放大" });
  if (view.width > 1100) {
    await bigger.click();
    const full = await drawer.boundingBox();
    expect(full?.width ?? 0, "made bigger").toBeGreaterThanOrEqual(
      view.width - 1,
    );
    await page.screenshot({
      path: `${SCREENS}/expand-${tag}-ui-wide-drawer-full.png`,
    });
  } else {
    // it already covers the window: nothing to make bigger
    await expect(bigger).toBeHidden();
  }
  await drawer.getByRole("button", { name: "關閉" }).click();
  await expect(drawer).toHaveCount(0);
}

/** The header's 「Bot 的畫面」 and the list of pictures in its drawer's title bar. */
export async function liveCases(page: Page, tag: string) {
  await page
    .locator(".top")
    .getByRole("button", { name: "Bot 的畫面" })
    .click();
  const pics = page.getByRole("button", { name: "要看哪一個" });
  // nothing can be looked at yet: the drawer lists every picture and why, not just "nothing to see"
  await expect(page.getByText("這段對話還沒開過瀏覽器").first()).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/live-empty-${tag}.png` });
  await pics.click();
  await expand(
    page,
    `${tag}-live-sources`,
    page.getByRole("listbox", { name: "要看哪一個" }),
    pics,
  );
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "關閉" }).click();
}

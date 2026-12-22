import { expect, type Locator, type Page } from "@playwright/test";
import { SCREENS } from "./helpers";

/** What every 「全部展開」 case measures with: in the window, off the opener, with a screenshot. */

const MARGIN = 8;

type Rect = { x: number; y: number; width: number; height: number };

const overlap = (a: Rect, b: Rect) =>
  Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x) > 1 &&
  Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y) > 1;

/** Screenshot the open thing, and assert it is inside the window and off its opener. */
export async function expand(
  page: Page,
  name: string,
  pop: Locator,
  opener?: Locator,
  also: Locator[] = [],
) {
  await expect(pop.first()).toBeVisible();
  await page.waitForTimeout(150);
  const box = await pop.first().boundingBox();
  const view = page.viewportSize();
  if (!box || !view) throw new Error(`${name}: nothing to measure`);
  const where = `${name} ${JSON.stringify(box)} in ${view.width}x${view.height}`;
  expect(box.x, where).toBeGreaterThanOrEqual(MARGIN);
  expect(box.y, where).toBeGreaterThanOrEqual(MARGIN);
  expect(box.x + box.width, where).toBeLessThanOrEqual(view.width - MARGIN);
  // a sheet as tall as its text can end a thousandth of a pixel lower
  expect(Math.floor(box.y + box.height), where).toBeLessThanOrEqual(
    view.height - MARGIN,
  );
  for (const o of [...(opener ? [opener] : []), ...also]) {
    const ob = await o.first().boundingBox();
    if (ob)
      expect(overlap(box, ob), `${name} covers its neighbour`).toBe(false);
  }
  await page.screenshot({ path: `${SCREENS}/expand-${name}.png` });
}

export async function dismiss(page: Page, pop: Locator) {
  await page.keyboard.press("Escape");
  if (await pop.first().isVisible()) {
    const v = page.viewportSize();
    await page.mouse.click((v?.width ?? 400) - 4, (v?.height ?? 600) / 2);
  }
  await expect(pop).toHaveCount(0);
}

/** Open menus and lists; the fixed samples on #/design (`.ds-static`) are not popups. */
export const menu = (page: Page) =>
  page.locator(
    ":is([role=menu], [role=listbox]):not(.ds-static, .ds-static *)",
  );

/** The drawer of this conversation's files: inside the window, the whole window on a phone. */
export async function filesDrawerCases(page: Page, tag: string) {
  const drawer = page.getByRole("dialog", { name: "這段對話的檔案" });
  await expect(drawer).toBeVisible();
  await page.waitForTimeout(300);
  const box = await drawer.boundingBox();
  const view = page.viewportSize();
  if (!box || !view) throw new Error("files drawer: nothing to measure");
  expect(box.x, "files drawer left").toBeGreaterThanOrEqual(0);
  expect(box.y, "files drawer top").toBeGreaterThanOrEqual(0);
  expect(box.x + box.width, "files drawer right").toBeLessThanOrEqual(
    view.width,
  );
  expect(box.y + box.height, "files drawer bottom").toBeLessThanOrEqual(
    view.height,
  );
  await page.screenshot({ path: `${SCREENS}/expand-${tag}-files-drawer.png` });
  await drawer.getByRole("button", { name: "關閉", exact: true }).click();
  await expect(drawer).toHaveCount(0);
}

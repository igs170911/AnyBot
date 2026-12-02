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
  expect(box.y + box.height, where).toBeLessThanOrEqual(view.height - MARGIN);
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

export const menu = (page: Page) => page.locator("[role=menu], [role=listbox]");

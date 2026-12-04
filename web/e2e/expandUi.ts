import { expect, type Page } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";

/** `#/design`: the shared Select list and the row's ⋯ menu stay in the window and off their buttons. */
export async function designPopoverCases(page: Page, tag: string) {
  await page.goto("/#/design");
  const pick = page.getByRole("button", { name: "挑一個" });
  // on a phone the filter's selects fold behind 篩選
  const fold = page.getByRole("button", { name: "篩選" });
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
}

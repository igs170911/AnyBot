import { expect, test } from "@playwright/test";
import { expand } from "./expandHelpers";
import { SCREENS } from "./helpers";
import { allowAsked, openShopDrawer, pressSignIn } from "./toolbarHelpers";

/** The toolbar of the Bot's browser: a popup shows up and goes away, the tabs list, the address, back and reload. */

// FR-br-13, FR-br-14
test("a sign-in popup shows in the picture, the tab list closes it, and the address and back work", async ({
  page,
  context,
}) => {
  test.setTimeout(150_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const shop = await openShopDrawer(page, context, "ToolbarA");
  const { drawer } = shop;
  try {
    const address = drawer.getByRole("textbox", { name: "網址" });
    await expect(address).toHaveValue(shop.site.url);
    await page.screenshot({ path: `${SCREENS}/browser-toolbar-1440.png` });
    // the shop's button opens a popup: the picture follows it
    await pressSignIn(page);
    await expect(address).toHaveValue(`${shop.site.url}login`, {
      timeout: 15_000,
    });
    await expect(
      drawer.getByRole("button", { name: "分頁（2）" }),
    ).toBeVisible();
    await page.screenshot({
      path: `${SCREENS}/browser-toolbar-popup-1440.png`,
    });
    // the list names both tabs; closing the popup goes back to the shop
    await drawer.getByRole("button", { name: "分頁（2）" }).click();
    const list = page.getByRole("menu", { name: "這段對話的分頁" });
    await expand(
      page,
      "desktop-browser-tabs",
      list,
      drawer.getByRole("button", { name: "分頁（2）" }),
    );
    await list.getByRole("button", { name: /關閉分頁.*登入/ }).click();
    await expect(address).toHaveValue(shop.site.url, { timeout: 15_000 });
    await expect(
      drawer.getByRole("button", { name: "分頁（1）" }),
    ).toBeVisible();
    // a typed address asks first, like the Bot's own open
    await address.fill(`${shop.site.url}second`);
    await address.press("Enter");
    await allowAsked(page, 4);
    await expect(address).toHaveValue(`${shop.site.url}second`, {
      timeout: 15_000,
    });
    await page.screenshot({
      path: `${SCREENS}/browser-toolbar-typed-1440.png`,
    });
    // #532: an address that is never opened says why, under the bar
    await address.fill("http://169.254.169.254/");
    await address.press("Enter");
    const why = drawer.getByRole("alert");
    await expect(why).toContainText("雲端中繼資料位址", { timeout: 15_000 });
    await expect(address).toHaveValue(`${shop.site.url}second`);
    await page.screenshot({
      path: `${SCREENS}/browser-toolbar-refused-1440.png`,
    });
    await drawer.getByRole("button", { name: "上一頁" }).click();
    await expect(address).toHaveValue(shop.site.url, { timeout: 15_000 });
    await expect(why).toHaveCount(0);
    await drawer.getByRole("button", { name: "重新整理" }).click();
    await expect(drawer.getByText("你在操作")).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SCREENS}/browser-toolbar-390.png` });
  } finally {
    await shop.stop();
  }
});

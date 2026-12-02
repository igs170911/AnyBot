import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

async function chooseLanguage(
  page: import("@playwright/test").Page,
  name: string,
) {
  await page.goto("/#/manage/system");
  await page
    .getByTestId("language-card")
    .getByText(name, { exact: true })
    .click();
}

test("language_switch_shows_english_then_back_to_chinese", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await chooseLanguage(page, "English");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByRole("heading", { name: "Manage" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/i18n-en-manage.png` });

  // it is a saved device setting: still English after a reload
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "en");

  await page.goto("/#/");
  await expect(page.getByRole("navigation", { name: "Sidebar" })).toBeVisible();
  const rail = await page
    .getByRole("navigation", { name: "Sidebar" })
    .innerText();
  // Bot and group names are the user's own data; the interface words are not
  expect(rail).toContain("Manage");
  expect(rail).not.toMatch(/管理|你|沒有/);
  await page.screenshot({ path: `${SCREENS}/i18n-en-chat-home.png` });

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/#/");
  await expect(
    page.getByRole("navigation", { name: "Main menu" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/i18n-en-phone.png` });

  await page.setViewportSize({ width: 1440, height: 900 });
  await chooseLanguage(page, "繁體中文");
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-Hant");
  await expect(page.getByRole("heading", { name: "管理" })).toBeVisible();
});

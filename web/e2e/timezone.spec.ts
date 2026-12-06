import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** 管理 › 系統 › 這台電腦和資料 › 時區 (FR-set-14): from the list only, typing narrows it; put back to the host's at the end. */

// FR-set-14
test("time zone: pick from the list by typing, saved, and back to the host's", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/system/machine");
  const card = page.getByTestId("needs-card");
  const button = card.getByRole("button", { name: "時區" });
  await expect(button).toContainText("跟主機（");
  await button.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/timezone-1440.png` });
  try {
    await button.click();
    const box = page.getByRole("searchbox", { name: "打字篩選" });
    await expect(box).toBeFocused();
    await box.fill("tokyo");
    const tokyo = page.getByRole("option", { name: "Asia/Tokyo", exact: true });
    await expect(tokyo).toBeVisible();
    await expect(
      page.getByRole("option", { name: "Europe/London" }),
    ).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/timezone-search-1440.png` });
    await tokyo.click();
    await expect(page.getByText("已儲存")).toBeVisible();
    await expect(button).toContainText("Asia/Tokyo");
    await page.reload();
    await expect(
      page.getByTestId("needs-card").getByRole("button", { name: "時區" }),
    ).toContainText("Asia/Tokyo");

    await page.setViewportSize({ width: 390, height: 844 });
    const again = page
      .getByTestId("needs-card")
      .getByRole("button", { name: "時區" });
    await again.scrollIntoViewIfNeeded();
    await again.click();
    await page.screenshot({ path: `${SCREENS}/timezone-390.png` });
    await page.keyboard.press("Escape");
  } finally {
    const r = await page.request.put("/api/settings/system.timezone", {
      data: { value: "" },
    });
    expect(r.ok()).toBe(true);
  }
});

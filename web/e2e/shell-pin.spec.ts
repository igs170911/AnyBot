import { expect, test } from "@playwright/test";
import { login } from "./helpers";

// With a mouse the frame is pinned to the window, so a page that scrolled or bounced past its end
// cannot push the rail and the page up (the Mac shell showed them pushed up with a blank band).
test("the_frame_is_pinned_to_the_window_with_a_mouse", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 808 });
  await login(page.context());
  await page.goto("/#/manage/bot/default");
  await expect(page.locator(".app")).toBeVisible();
  const got = await page.evaluate(() => {
    const app = document.querySelector(".app") as HTMLElement;
    const r = app.getBoundingClientRect();
    return {
      position: getComputedStyle(app).position,
      overscroll: getComputedStyle(document.documentElement)
        .overscrollBehaviorY,
      top: r.top,
      bottom: r.bottom,
    };
  });
  expect(got).toEqual({
    position: "fixed",
    overscroll: "none",
    top: 0,
    bottom: 808,
  });
});

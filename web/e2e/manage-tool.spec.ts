import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** The 「管理 AnyBot」 switch on a Bot's page: off by default, saved when turned on. */

test("a Bot's page has the 管理 AnyBot switch, off until turned on", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "ManageB" },
  });
  const { id } = (await r.json()) as { id: number };
  try {
    await page.goto(`/#/manage/bot/${id}`);
    const sw = page.getByRole("switch", { name: "管理 AnyBot", exact: true });
    await expect(sw).toHaveAttribute("aria-checked", "false");
    await sw.click();
    await expect(sw).toHaveAttribute("aria-checked", "true");
    const got = await context.request.get(
      `/api/settings/bot.tools.manage?bot=${id}`,
    );
    expect(((await got.json()) as { value: boolean }).value).toBe(true);
    await sw.scrollIntoViewIfNeeded();
    await page.evaluate(() => window.scrollBy(0, -200));
    await page.screenshot({ path: `${SCREENS}/manage-switch-1440.png` });
    await page.setViewportSize({ width: 390, height: 844 });
    await sw.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/manage-switch-390.png` });
  } finally {
    await context.request.delete(`/api/bots/${id}`);
  }
});

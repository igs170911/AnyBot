import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, pick, SCREENS } from "./helpers";

/** The calendar's right-click menu: pause, go on, delete with 復原, and a new schedule at a time. */

const DIR = path.join(SCREENS, "schedule");
const NAME = "右鍵晨報";

const menu = (page: Page, name: string) => page.getByRole("menu", { name });

/** Right-click `what` and pick a line of the menu, which is inside the window. */
async function choose(
  page: Page,
  what: ReturnType<Page["locator"]>,
  line: string,
) {
  await what.click({ button: "right" });
  const m = menu(page, "排程操作");
  await expect(m).toBeVisible();
  const box = await m.boundingBox();
  const view = page.viewportSize();
  expect(box && view && box.x >= 0 && box.y >= 0).toBeTruthy();
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(1440);
  expect((box?.y ?? 0) + (box?.height ?? 0)).toBeLessThanOrEqual(900);
  await m.getByRole("menuitem", { name: line, exact: true }).click();
  await expect(m).toHaveCount(0);
}

test("the right-click menu pauses, goes on, deletes and adds a schedule", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await fakeService();
  const bot = await makeBot(context, "右鍵助理", [svc]);
  const flows = async () => {
    const r = await page.request.get("/api/flows");
    return ((await r.json()) as { flows: { id: number; name: string }[] })
      .flows;
  };
  try {
    const r = await context.request.post("/api/flows", {
      data: {
        name: NAME,
        graph: {
          nodes: [
            {
              id: 1,
              x: 0,
              y: 0,
              type: "trigger",
              on: "schedule",
              rule: { freq: "days", every: 1, time: "09:00" },
            },
            {
              id: 2,
              x: 320,
              y: 0,
              type: "bot",
              bot,
              task: "找新聞",
              files: false,
            },
          ],
          edges: [{ from: 1, to: 2 }],
          notes: [],
        },
      },
    });
    expect(r.ok(), await r.text()).toBeTruthy();
    const chips = (state: string) =>
      page.getByRole("button", { name: `09:00 ${NAME} ${state}` });
    await page.goto("/#/schedule");
    // next week has all seven, whatever the time is now
    await page.getByRole("button", { name: "往後" }).click();
    await expect(chips("還沒到")).toHaveCount(7);

    await chips("還沒到").nth(2).click({ button: "right" });
    await expect(menu(page, "排程操作")).toBeVisible();
    await page.screenshot({ path: `${DIR}/menu-1440.png` });
    await page.keyboard.press("Escape");
    await expect(menu(page, "排程操作")).toHaveCount(0);

    await choose(page, chips("還沒到").nth(2), "暫停排程");
    await expect(chips("已暫停")).toHaveCount(7);
    await expect(page.locator(".sch-aside")).not.toContainText(NAME);
    await page.screenshot({ path: `${DIR}/menu-paused-1440.png` });
    // the last column: the menu turns back into the window
    await choose(page, chips("已暫停").last(), "繼續排程");
    await expect(chips("還沒到")).toHaveCount(7);
    await expect(page.locator(".sch-aside")).toContainText(NAME);

    await choose(page, chips("還沒到").first(), "刪除排程");
    await expect(chips("還沒到")).toHaveCount(0);
    expect((await flows()).some((f) => f.name === NAME)).toBe(false);
    await page.getByRole("button", { name: "復原" }).click();
    await expect(chips("還沒到")).toHaveCount(7);

    // an empty time: the form starts at that day and hour
    const cell = page.locator(".sch-cell[data-slot-at]").filter({
      hasNot: page.locator(".ev-chip"),
    });
    const free = cell.nth(16); // two hours down, in the third column
    const at = new Date(Number(await free.getAttribute("data-slot-at")));
    const time = `${String(at.getHours()).padStart(2, "0")}:00`;
    await free.click({ button: "right" });
    await menu(page, "時段操作")
      .getByRole("menuitem", { name: "在此時間新增排程" })
      .click();
    const form = page.getByRole("dialog", { name: "新排程" });
    await expect(form.getByLabel("時間")).toHaveValue(time);
    await pick(form, "誰", "右鍵助理");
    await form.getByRole("textbox", { name: "做什麼" }).fill("右鍵新增的");
    await page.screenshot({ path: `${DIR}/menu-add-1440.png` });
    await form.getByRole("button", { name: "建立" }).click();
    await expect(form).toHaveCount(0);
    const made = page.getByRole("button", {
      name: `${time} 右鍵新增的 還沒到`,
    });
    await expect(made).toHaveCount(1); // weekly, on the day that was clicked
    const slot = page.locator(".sch-cell").filter({ has: made });
    await expect(slot).toHaveAttribute("data-slot-at", String(at.getTime()));
    await page.screenshot({ path: `${DIR}/menu-added-1440.png` });
  } finally {
    for (const f of await flows())
      if (f.name.startsWith("右鍵"))
        await context.request.delete(`/api/flows/${f.id}`);
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
});

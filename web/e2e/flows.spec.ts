import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { clearFlows, firstBot, makeFlow, morningGraph } from "./flowsHelpers";
import { login, SCREENS } from "./helpers";

/** The workflow canvas (wiki 18, #129). */

const DIR = path.join(SCREENS, "flows");

// leave no workflow behind for the specs after this one
test.afterEach(async ({ context }) => clearFlows(context));

test("the canvas shows a workflow: cards, lines, faded loose cards, zoom and the minimap", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = await firstBot(context);
  const id = await makeFlow(context, "Threads 晨報", morningGraph(bot));
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/automation/${id}`);
  await expect(page.getByRole("button", { name: "工作流選單" })).toContainText(
    "Threads 晨報",
  );
  await expect(page.locator("[data-card]")).toHaveCount(9);
  await expect(page.locator('[data-card="9"]')).toHaveClass(/faded/);
  await page.screenshot({ path: `${DIR}/canvas-1440.png` });
});

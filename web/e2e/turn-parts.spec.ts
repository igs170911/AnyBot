import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** An answer with steps: what the Bot said on the way folds with the steps, the answer stands alone. */

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

test("what_was_said_on_the_way_folds_with_the_steps_and_the_answer_stands_alone", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s) =>
    s.results === 0
      ? { call: [{ name: "now", args: {} }], say: "我先看一下現在幾點。" }
      : s.results === 1
        ? {
            call: [{ name: "now", args: {} }],
            say: "再對一次時間，確定沒看錯。",
          }
        : {
            say: "## 結論\n\n現在是**下午**。\n\n- 兩次查到的時間一樣\n- 不用再改",
          },
  );
  await login(context);
  const bot = await loopBot(context, "過程Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill("現在幾點");
  await page.getByLabel("訊息").press("Enter");
  const answer = page.locator(".reply .text").last();
  await expect(answer).toContainText("下午");
  await expect(answer).not.toContainText("我先看一下");
  await page.screenshot({ path: `${SCREENS}/turn-parts-folded.png` });
  await page.getByRole("button", { name: /過程（2 個步驟）/ }).click();
  const trail = page.locator(".steps");
  await expect(trail.locator(".step-say")).toHaveCount(2);
  await expect(trail).toContainText("我先看一下現在幾點。");
  await expect(trail.locator(".step-line")).toHaveCount(2);
  await page.screenshot({ path: `${SCREENS}/turn-parts-open.png` });
  await svc.stop();
});

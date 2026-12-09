import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move, type Seen } from "./loopHelpers";

/** /goal in the chat: the independent check of the goal shows as one line under the answer. */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

const OPEN = "- [ ] 目標：簡介改好\n- [ ] 驗收：IG 截圖是新簡介\n- [x] 改簡介";
const TICKED =
  "- [x] 目標：簡介改好\n- [x] 驗收：IG 截圖是新簡介\n- [x] 改簡介";

/** The check fails once (no screenshot), then passes; the worker ticks the goal again after the first. */
function goal() {
  let checks = 0;
  return (s: Seen): Move => {
    if (s.system.includes("【驗收】")) {
      checks += 1;
      return checks === 1
        ? {
            say: '{"passed": false, "gaps": ["沒有 IG 截圖"], "blocking": "none"}',
          }
        : { say: '{"passed": true, "gaps": [], "blocking": "none"}' };
    }
    if (s.results === 0)
      return { call: [{ name: "work_notes", args: { notes: OPEN } }] };
    if (s.user.includes("驗收還沒過") && s.results === 1)
      return { call: [{ name: "work_notes", args: { notes: TICKED } }] };
    return { say: "簡介改好了，截圖在上面。" };
  };
}

test("a goal is checked: not passed sends the gap back, then it passes", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(goal());
  await login(context);
  const bot = await loopBot(context, "驗收Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "/goal 簡介改好");
  const line = page.locator(".goal-verdict").last();
  await expect(line).toContainText("驗收通過（第 2 輪）", { timeout: 20_000 });
  await expect(line.locator(".goal-verdict-gaps")).toHaveCount(0);
  await page.screenshot({ path: `${SCREENS}/goal-verdict.png` });
  // the check saw the criteria, and the worker was told what was missing
  const checks = svc.seen.filter((s) => s.system.includes("【驗收】"));
  expect(checks).toHaveLength(2);
  expect(checks[0]?.user).toContain("IG 截圖是新簡介");
  expect(svc.seen.some((s) => s.user.includes("沒有 IG 截圖"))).toBeTruthy();
  await svc.stop();
});

test("a check that needs the person shows what is missing and asks them", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s: Seen): Move => {
    if (s.system.includes("【驗收】"))
      return {
        say: '{"passed": false, "gaps": ["IG 要先登入才看得到個人頁"], "blocking": "needs_person"}',
      };
    if (s.stuck)
      return {
        say: '{"summary": "要登入 IG", "tried": "打開個人頁", "why": "沒登入", "methods": [], "need": "請你登入 IG"}',
      };
    if (s.results === 0)
      return { call: [{ name: "work_notes", args: { notes: OPEN } }] };
    return { say: "簡介改好了。" };
  });
  await login(context);
  const bot = await loopBot(context, "要你處理Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "/goal 簡介改好");
  const line = page.locator(".goal-verdict").last();
  await expect(line).toContainText("驗收：要你處理", { timeout: 20_000 });
  await expect(line.locator(".goal-verdict-gaps")).toContainText(
    "IG 要先登入才看得到個人頁",
  );
  await page.screenshot({ path: `${SCREENS}/goal-verdict-person.png` });
  // the turn waits at the stuck card: stop it so nothing is left running
  await context.request.post(`/api/bots/${bot}/stop`);
  await svc.stop();
});

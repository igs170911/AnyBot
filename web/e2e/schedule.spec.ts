import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";
import { login, pick, realBot, SCREENS } from "./helpers";

/** 自動化 › 日程 (wiki 17): 「＋ 排程」, the week, the card, 現在跑一次 on the real model, pause, month, day, phone. */

const DIR = path.join(SCREENS, "schedule");
const TASK = "用一句話說今天星期幾";

// husky answers within seconds, but under load a run can take a while
test.setTimeout(180_000);

const WD = ["日", "一", "二", "三", "四", "五", "六"];
/** Today's weekday, which the form starts with. */
const today = () => [WD[new Date().getDay()]];
/** 「12/7（一）09:00」: the first of these weekdays at 09:00 still to come. */
function nextOf(days: string[]) {
  for (let i = 0; i < 8; i++) {
    const d = new Date();
    d.setDate(d.getDate() + i);
    d.setHours(9, 0, 0, 0);
    if (d.getTime() > Date.now() && days.includes(WD[d.getDay()]))
      return `${d.getMonth() + 1}/${d.getDate()}（${WD[d.getDay()]}）09:00`;
  }
  return "";
}

/** The newest run of a workflow once it has ended. */
async function ended(page: Page, flow: number) {
  await expect
    .poll(
      async () => {
        const r = await page.request.get(`/api/flows/${flow}/runs`);
        const { runs } = (await r.json()) as { runs: { state: string }[] };
        return runs[0]?.state ?? "";
      },
      { timeout: 120_000 },
    )
    .toMatch(/done|failed/);
}

test("a schedule is made with the form, shown on the calendar, run now and paused", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const bot = await realBot(context, "排程助理");
  let flow = 0;
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/schedule");
    await expect(page.getByRole("heading", { name: "自動化" })).toBeVisible();
    await page.screenshot({ path: `${DIR}/empty-1440.png` });

    // 「＋ 排程」: who, when (weekly, Monday and Thursday at 09:00), what
    await page.getByRole("button", { name: "排程", exact: true }).click();
    const form = page.getByRole("dialog", { name: "新排程" });
    await pick(form, "誰", "排程助理");
    for (const d of ["一", "四"]) {
      const b = form.getByRole("button", { name: d, exact: true });
      if ((await b.getAttribute("aria-pressed")) !== "true") await b.click();
    }
    await form.getByRole("textbox", { name: "做什麼" }).fill(TASK);
    await expect(
      form.getByText(`下次：${nextOf(["一", "四", ...today()])}`),
    ).toBeVisible();
    await page.screenshot({ path: `${DIR}/form-1440.png` });
    // its pickers stay in the window and off their openers
    const who = form.getByRole("button", { name: "誰", exact: true });
    await who.click();
    await expand(page, "schedule-who-1440", menu(page), who);
    await page.keyboard.press("Escape");
    await form.getByRole("button", { name: "進階" }).click();
    const adv = form.getByRole("button", { name: "其他頻率", exact: true });
    await adv.click();
    await expand(page, "schedule-advanced-1440", menu(page), adv);
    await page.keyboard.press("Escape");

    // a wrong rule is said in red and not saved
    for (const d of ["一", "二", "三", "四", "五", "六", "日"]) {
      const b = form.getByRole("button", { name: d, exact: true });
      if ((await b.getAttribute("aria-pressed")) === "true") await b.click();
    }
    await expect(form.getByText("每週要選至少一天")).toBeVisible();
    // every day, late tonight, so this week shows times to come
    await form.getByText("每天", { exact: true }).click();
    await form.getByLabel("時間").fill("23:30");
    await expect(form.getByText(/^下次：.*23:30/)).toBeVisible();
    await form.getByRole("button", { name: "建立" }).click();
    await expect(form).toHaveCount(0);

    const flows = (await (await page.request.get("/api/flows")).json()) as {
      flows: { id: number; name: string }[];
    };
    flow = flows.flows.find((f) => f.name === TASK)?.id ?? 0;
    expect(flow).toBeGreaterThan(0);
    const upcoming = page.locator(".sch-aside");
    await expect(page.locator(".sch-aside")).toContainText(TASK);
    await expect(page.locator(".ev-planned").first()).toBeVisible();
    await page.screenshot({ path: `${DIR}/week-1440.png` });

    // the card, and 現在跑一次 on the real model
    await page.locator(".sch-up-row").first().click();
    const card = page.getByRole("dialog", { name: TASK });
    await expect(card).toContainText("排程助理");
    await expect(card).toContainText("每天");
    await expect(card).toContainText("還沒跑過");
    await page.screenshot({ path: `${DIR}/card-1440.png` });
    await card.getByRole("button", { name: "現在跑一次" }).click();
    await expect(card).toHaveCount(0);
    await ended(page, flow);
    const ran = page.locator(".ev-ran", { hasText: "手動" }).first();
    await expect(ran).toBeVisible();
    await page.screenshot({ path: `${DIR}/week-ran-1440.png` });
    // a run opens its conversation
    await ran.click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${bot}/\\d+`));
    // the conversation list keeps it apart under 排程的對話
    await page.locator(".top .ts-btn").click();
    const sw = page.getByRole("dialog", { name: "切換對話" });
    await sw.getByRole("button", { name: /排程的對話/ }).click();
    await expect(sw).toContainText(`〔排程〕${TASK}`);
    await page.screenshot({ path: `${DIR}/threads-scheduled-1440.png` });
    await dismiss(page, sw);

    // pause: grey on the calendar, gone from 即將執行
    await page.goto("/#/schedule");
    await page.locator(".sch-up-row").first().click();
    await page
      .getByRole("dialog", { name: TASK })
      .getByRole("button", { name: "暫停" })
      .click();
    await expect(page.locator(".ev-paused").first()).toBeVisible();
    await expect(upcoming).not.toContainText(TASK);
    await page.screenshot({ path: `${DIR}/paused-1440.png` });
    await page.locator(".ev-paused").first().click();
    await page
      .getByRole("dialog", { name: TASK })
      .getByRole("button", { name: "繼續" })
      .click();
    await expect(page.locator(".ev-planned").first()).toBeVisible();

    // month and day
    await page.getByText("月", { exact: true }).click();
    await expect(page.locator(".sch-month")).toBeVisible();
    await page.screenshot({ path: `${DIR}/month-1440.png` });
    await page.locator(".sch-today .sch-mday").click();
    await expect(page.locator(".sch-grid")).toBeVisible();
    await page.screenshot({ path: `${DIR}/day-1440.png` });

    // a phone: a list from three days ago
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/schedule");
    await page.reload();
    await expect(page.getByText(/^今天・/)).toBeVisible();
    await page.screenshot({ path: `${DIR}/phone-390.png` });
    await page.getByRole("button", { name: "排程", exact: true }).click();
    const phoneForm = page.getByRole("dialog", { name: "新排程" });
    await page.screenshot({ path: `${DIR}/form-390.png` });
    const pwho = phoneForm.getByRole("button", { name: "誰", exact: true });
    await pwho.click();
    await expand(page, "schedule-who-390", menu(page), pwho);
    const scroll = await page.evaluate(
      () => document.documentElement.scrollWidth,
    );
    expect(scroll).toBeLessThanOrEqual(390);
  } finally {
    if (flow) await context.request.delete(`/api/flows/${flow}`);
    await context.request.delete(`/api/bots/${bot}`);
  }
});

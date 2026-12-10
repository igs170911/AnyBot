import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, seeHow } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** A job of five steps that finished is looked back at and learned as a skill, which the margin note can take back (M4-29). */

const WORK = path.resolve(import.meta.dirname, "../../target/e2e-work");
const NAME = "e2e-learn 報表";
const DRAFT = JSON.stringify({
  name: NAME,
  description: "本機：每週整理報表時用",
  instructions: "## 步驟\n1. 依序跑五個步驟\n## 陷阱\n（還沒有）",
  why: "學會整理報表",
});

const job = (s: { results: number }): Move =>
  s.results === 0
    ? {
        call: [1, 2, 3, 4, 5].map((n) => ({
          name: "shell",
          args: { command: `echo step${n}` },
        })),
        say: "我來做。",
      }
    : { say: "五個步驟都做完了。" };

// M4-29.2, M4-29.5, FR-rule-15
test("a finished job of five steps is learned as a skill at once and can be taken back", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(job, { learn: DRAFT });
  await login(context);
  const work = path.join(WORK, `learn-${Date.now()}`);
  mkdirSync(work, { recursive: true });
  const bot = await loopBot(context, "學做法Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": work,
    "bot.permission_mode": "rules",
  });
  let skill: number | undefined;
  try {
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("幫我整理這週的報表");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText("做完了", {
      timeout: 30_000,
    });
    // after the quiet time the job is looked back at; the skill is in the library at once (M4-29.5)
    const margin = page.locator("[data-margin-note]");
    // it folds into the answer's 「看過程」, so the chat stays clean
    await expect(async () => {
      await seeHow(page);
      await expect(margin).toContainText(`學會了「${NAME}」`, {
        timeout: 1_000,
      });
    }).toPass({ timeout: 60_000 });
    await page.screenshot({ path: `${SCREENS}/learn-offer-1440.png` });
    const mine = async () =>
      (
        (await (await context.request.get("/api/skills")).json()) as {
          skills: { id: number; name: string; source: string }[];
        }
      ).skills.find((s) => s.name === NAME);
    const saved = await mine();
    skill = saved?.id;
    expect(saved?.source).toBe("bot");
    // 「不要這個」 takes it back
    await margin.getByRole("button", { name: "更多" }).click();
    await page.screenshot({ path: `${SCREENS}/learn-menu-1440.png` });
    await page.getByRole("menuitem", { name: "不要這個" }).click();
    await expect(margin).toContainText("已拿掉");
    expect(await mine()).toBeUndefined();
    skill = undefined;
  } finally {
    if (skill !== undefined)
      await context.request.delete(`/api/skills/${skill}`);
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
});

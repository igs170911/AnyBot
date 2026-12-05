import { expect, type Page, test } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";
import { login } from "./helpers";

/** 全部展開 for 自動化 › 日程 (its own file: expand.spec.ts is at the file-length limit): the 「＋ 排程」 form's pickers and the card. */

/** A schedule of this spec's own, removed after it. */
let made = 0;
test.afterEach(async ({ context }) => {
  if (made) await context.request.delete(`/api/flows/${made}`);
  made = 0;
});

async function seed(context: Parameters<typeof login>[0]) {
  await login(context);
  const bots = (await (await context.request.get("/api/bots")).json()) as {
    bots: { id: number; kind: string }[];
  };
  const bot = bots.bots.find((b) => b.kind === "bot")?.id ?? 0;
  const r = await context.request.post("/api/flows", {
    data: {
      name: "展開的排程",
      graph: {
        nodes: [
          {
            id: 1,
            type: "trigger",
            on: "schedule",
            rule: { freq: "days", time: "23:50" },
          },
          { id: 2, type: "bot", bot, task: "展開" },
        ],
        edges: [{ from: 1, to: 2 }],
      },
    },
  });
  made = ((await r.json()) as { id: number }).id;
}

async function cases(page: Page, tag: string) {
  await page.goto("/#/schedule");
  await page.reload();
  await page.getByRole("button", { name: "排程", exact: true }).click();
  const form = page.getByRole("dialog", { name: "新排程" });
  await expand(page, `${tag}-schedule-form`, form);
  const who = form.getByRole("button", { name: "誰", exact: true });
  await who.click();
  await expand(page, `${tag}-schedule-who`, menu(page), who);
  await page.keyboard.press("Escape");
  await form.getByRole("button", { name: "進階" }).click();
  const adv = form.getByRole("button", { name: "其他頻率", exact: true });
  await adv.click();
  await expand(page, `${tag}-schedule-advanced`, menu(page), adv);
  await page.keyboard.press("Escape");
  await form.getByRole("button", { name: "取消" }).click();
  await page.locator(".sch-up-row").first().click();
  const card = page.getByRole("dialog", { name: "展開的排程" });
  await expand(page, `${tag}-schedule-card`, card);
  await dismiss(page, card);
}

test("expand_schedule_desktop", async ({ page, context }) => {
  await seed(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await cases(page, "desktop");
});

test("expand_schedule_phone", async ({ page, context }) => {
  await seed(context);
  await page.setViewportSize({ width: 390, height: 844 });
  await cases(page, "phone");
  await expect(page.locator(".sch-phone")).toBeVisible();
});

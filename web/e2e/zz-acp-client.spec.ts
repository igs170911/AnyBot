import { existsSync, mkdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** Level A: an external agent's own file and terminal work is done by AnyBot. */

const FAKE = path.resolve(
  import.meta.dirname,
  "../../target/debug/fake_acp_agent",
);
const WORK = path.resolve(import.meta.dirname, "../../target/e2e-work");

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

test("the models page shows level A for an agent that uses AnyBot's files and terminal", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const p = await context.request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: "gemini",
      name: "等級 A",
      launch: `${FAKE} aclient`,
    },
  });
  const id = ((await p.json()) as { id: number }).id;
  expect(
    (await context.request.post(`/api/providers/${id}/test`)).ok(),
  ).toBeTruthy();
  await page.goto("/#/manage/models");
  await expect(
    page.locator(".ui-list-row", { hasText: "等級 A" }),
  ).toContainText("A 級");
  await page.screenshot({ path: `${SCREENS}/acp-level-a.png` });
});

test("the agent's file write and command each ask first, then run as AnyBot's tools", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const dir = path.join(WORK, `acp-a-${Date.now()}`);
  mkdirSync(dir, { recursive: true });
  const p = await context.request.post("/api/providers", {
    data: {
      mode: "agent",
      agent_kind: "claude",
      name: "A 級服務",
      launch: `${FAKE} aclient`,
    },
  });
  const pid = ((await p.json()) as { id: number }).id;
  const b = await context.request.post("/api/bots", { data: { name: "甲" } });
  const bot = ((await b.json()) as { id: number }).id;
  await context.request.put(`/api/bots/${bot}/models`, {
    data: {
      main: { provider_id: pid, model: "default", thinking: "auto" },
      fallbacks: [],
    },
  });
  for (const [key, value] of Object.entries({
    "bot.permission_mode": "ask_all",
    "bot.tools.files": true,
    "bot.work_dir": dir,
  })) {
    const r = await context.request.put(`/api/settings/${key}?bot=${bot}`, {
      data: { value },
    });
    expect(r.ok(), `${key}: ${r.status()}`).toBeTruthy();
  }
  await page.goto(`/#/chat/${bot}`);
  const target = path.join(dir, "out.txt");
  // the command reads the new file back: a change nobody looked at again is sent
  // back to the agent to be checked, which would make it ask a third time
  await say(
    page,
    `fs_write:${target}|hello from the agent\nterm:cat ${target}`,
  );
  await expect(card(page)).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/acp-client-card.png` });
  await card(page).getByRole("button", { name: "這次允許" }).click();
  await expect(card(page)).toBeVisible();
  await card(page).getByRole("button", { name: "這次允許" }).click();
  await expect(page.locator(".reply .text").last()).toContainText(
    "term=hello from the agent;exit=0;",
  );
  expect(existsSync(target)).toBeTruthy();
  expect(readFileSync(target, "utf8")).toBe("hello from the agent");
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
  await expect(page.locator(".step-line")).toHaveCount(2);
  await expect(page.locator(".step-line").first()).toContainText("edit_file");
  await expect(page.locator(".step-line").last()).toContainText("shell");
});

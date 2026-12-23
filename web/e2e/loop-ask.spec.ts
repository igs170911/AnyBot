import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** The Bot's question card (ask_user, FR-chat-16) in the chat. */

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

/** Ask where to deploy, then repeat what the user answered. */
const asking = (s: Seen) =>
  s.results === 0
    ? {
        call: [
          {
            name: "ask_user",
            args: { question: "要部署到哪裡？", choices: ["正式機", "測試機"] },
          },
        ],
        say: "部署之前先問一下。",
      }
    : {
        say: `好，照你說的：${s.toolOut.includes("測試機") ? "測試機" : "先備份"}。`,
      };

// FR-chat-16
test("the question card waits for a choice and the Bot goes on with it", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(asking);
  await login(context);
  const bot = await loopBot(context, "部署小幫手", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "幫我部署");
  const card = page.getByRole("region", { name: "部署小幫手 問你" });
  await expect(card).toBeVisible();
  await expect(card).toContainText("要部署到哪裡？");
  await expect(page.locator(".mood")).toContainText("等你回答");
  await page.screenshot({ path: `${SCREENS}/ask-card.png` });
  // the card is part of the conversation: it is still there after a reload
  await page.reload();
  await expect(card).toBeVisible();
  await card.getByRole("button", { name: "測試機" }).click();
  await expect(page.locator(".reply .text").last()).toContainText(
    "照你說的：測試機",
  );
  await expect(card).toHaveCount(0);
  expect(svc.seen[0]?.tools).toContain("ask_user");
  expect(svc.seen[1]?.toolOut).toContain("使用者回答：測試機");
  await svc.stop();
});

// FR-chat-16
test("on a phone the answer is typed in the chat's own box, the only one", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const svc = await loopService(asking);
  await login(context);
  const bot = await loopBot(context, "手機小幫手", svc);
  await page.goto(`/#/chat/${bot}`);
  await say(page, "幫我部署");
  const card = page.getByRole("region", { name: "手機小幫手 問你" });
  await expect(card).toBeVisible();
  await expect(page.locator(".mood")).toContainText("等你回答");
  await expect(page.getByRole("textbox")).toHaveCount(1);
  const box = page.getByLabel("訊息");
  await expect(box).toHaveAttribute("placeholder", "回答 手機小幫手");
  await box.fill("先備份");
  await page.screenshot({ path: `${SCREENS}/ask-card-phone.png` });
  await page.getByRole("button", { name: "回答", exact: true }).click();
  await expect(page.locator(".reply .text").last()).toContainText(
    "照你說的：先備份",
  );
  await expect(card).toHaveCount(0);
  expect(svc.seen[1]?.toolOut).toContain("使用者回答：先備份");
  // what was said stays in the conversation, also after a reload
  await page.reload();
  await expect(
    page.getByRole("list", { name: "你回答過的問題" }),
  ).toContainText("要部署到哪裡？ 你回答：先備份");
  await svc.stop();
});

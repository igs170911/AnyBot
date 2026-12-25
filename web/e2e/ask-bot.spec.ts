import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** A Bot asks another one for help (ask_bot, wiki 106): the two conversations link to each other. */

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

async function shoot(page: Page, name: string) {
  const looks = [
    { tag: "1440", width: 1440, height: 900, scheme: "light" },
    { tag: "1440-dark", width: 1440, height: 900, scheme: "dark" },
    { tag: "390", width: 390, height: 844, scheme: "light" },
  ] as const;
  for (const v of looks) {
    await page.setViewportSize({ width: v.width, height: v.height });
    await page.emulateMedia({ colorScheme: v.scheme });
    await page.waitForTimeout(300);
    await page.screenshot({ path: `${SCREENS}/ask-bot-${name}-${v.tag}.png` });
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.emulateMedia({ colorScheme: "light" });
}

// FR-ask-1, FR-ask-2, FR-ask-3
test("a_bot_asks_another_and_the_two_conversations_link_to_each_other", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const helper = await loopService(() => ({ say: "二" }));
  const boss = await loopService((s) =>
    s.results === 0
      ? {
          call: [
            { name: "ask_bot", args: { bot: "問乙", question: "一加一？" } },
          ],
        }
      : { say: "問乙說：二" },
  );
  try {
    await login(context, { bot: false });
    const a = await loopBot(context, "問甲", boss);
    const b = await loopBot(context, "問乙", helper);
    await page.goto(`/#/chat/${a}`);
    const box = page.getByLabel("訊息");
    await box.fill("算一加一");
    await box.press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText(
      "問乙說：二",
    );
    expect(boss.seen[0]?.tools).toContain("ask_bot");
    expect(boss.seen[0]?.system).toContain("可以找的 Bot");
    expect(helper.seen[0]?.user).toContain("問甲 問你：一加一？");
    // A's steps: 「問了 @問乙」
    await page.locator(".reply .text").first().hover();
    await page.locator(".msg-row:not(.user) .msg-more").first().click();
    await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
    const step = page.locator(".step-ask");
    await expect(step).toContainText("問了");
    await expect(step.locator("a.mention")).toHaveText("@問乙");
    await shoot(page, "steps");
    // the tag opens the conversation B answered in; it begins with 「@問甲 問你：」
    await step.locator("a.mention").click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${b}/\\d+`));
    const asked = page.locator(".msg-row.user .asked-by");
    await expect(asked).toContainText("@問甲");
    await expect(page.locator(".msg-row.user")).toContainText("一加一？");
    await expect(page.locator(".reply .text").last()).toContainText("二");
    await shoot(page, "asked");
    // and the tag goes back to A's conversation
    await asked.locator("a.mention").click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${a}/\\d+`));
    await expect(page.locator(".reply .text").last()).toContainText(
      "問乙說：二",
    );
  } finally {
    await boss.stop();
    await helper.stop();
  }
});

// #449 9.2, 9.3: @ in a one-to-one chat asks that Bot; one conversation for the two of them
test("naming_a_bot_asks_it_and_the_two_keep_one_conversation", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const helper = await loopService(() => ({ say: "二" }));
  // the boss never asks by itself: it only answers with what came back
  const boss = await loopService((s) => ({
    say: s.results === 0 ? "沒有問" : "找乙說：二",
  }));
  const made: number[] = [];
  try {
    await login(context, { bot: false });
    const a = await loopBot(context, "找甲", boss);
    const b = await loopBot(context, "找乙", helper);
    made.push(a, b);
    await page.goto(`/#/chat/${a}`);
    const box = page.getByLabel("訊息");
    await box.fill("@找");
    const list = page.getByRole("list", { name: "可以找的 Bot" });
    await expect(list.getByRole("button", { name: "找乙" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/ask-bot-at-list-1440.png` });
    await list.getByRole("button", { name: "找乙" }).click();
    await expect(box).toHaveValue("@找乙 ");
    await box.pressSequentially("幫我算一加一");
    await box.press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText(
      "找乙說：二",
    );
    expect(helper.seen[0]?.user).toContain("找甲 問你：@找乙 幫我算一加一");
    // under the answer, not behind the steps
    const line = page.locator(".reply .asked-line");
    await expect(line).toContainText("問了");
    await expect(line.locator("a.mention")).toHaveText("@找乙");
    await shoot(page, "mention");
    await line.locator("a.mention").click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${b}/\\d+/\\d+`));
    const first = page.url();
    const asked = page.locator(".msg-row.user .asked-by");
    await expect(asked).toContainText("@找甲");
    await shoot(page, "mention-asked");
    await asked.locator("a.mention").click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${a}/\\d+/\\d+`));
    // the second time it is the same conversation, with both questions in it
    // the address changes a moment before the page does: what is typed then goes to 找乙's box
    await expect(box).toHaveAttribute("placeholder", "傳訊息給 找甲");
    await box.fill("@找乙 再算一次");
    await box.press("Enter");
    await expect(page.locator(".reply .asked-line")).toHaveCount(2);
    await page.locator(".reply .asked-line a.mention").last().click();
    await expect(page.locator(".msg-row.user")).toHaveCount(2);
    expect(page.url().split("/").slice(0, 6).join("/")).toBe(
      first.split("/").slice(0, 6).join("/"),
    );
    await shoot(page, "mention-twice");
  } finally {
    for (const id of made) await context.request.delete(`/api/bots/${id}`);
    await boss.stop();
    await helper.stop();
  }
});

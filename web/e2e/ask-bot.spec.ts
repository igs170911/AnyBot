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

import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, SCREENS } from "./helpers";

/** A Bot's name in a message, in the accent colour with no background (使用者 12-04), that opens the Bot's chat. */
async function checkTag(page: Page, scope: string, name: string, id: number) {
  const tag = page.locator(`${scope} a.mention`, { hasText: name }).first();
  await expect(tag).toBeVisible();
  // asked again until it holds: the message may draw again (and the old tag leave the page, with no style) in between
  const look = () =>
    tag.evaluate((el) => {
      const s = getComputedStyle(el);
      return { bg: s.backgroundColor, color: s.color };
    });
  await expect.poll(async () => (await look()).bg).toBe("rgba(0, 0, 0, 0)");
  const body = await page.evaluate(() => getComputedStyle(document.body).color);
  await expect.poll(async () => (await look()).color).not.toBe(body);
  await expect(tag).toHaveAttribute("href", `#/chat/${id}`);
  return tag;
}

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
    await page.screenshot({ path: `${SCREENS}/mention-${name}-${v.tag}.png` });
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.emulateMedia({ colorScheme: "light" });
}

async function send(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

test("a_mention_in_a_chat_is_a_tag_that_opens_that_bots_chat", async ({
  page,
  context,
}) => {
  try {
    await login(context, { bot: false });
    const idA = await makeBot(context, "麥甲", ["husky"]);
    const idB = await makeBot(context, "麥乙", ["husky"]);
    await page.goto(`/#/chat/${idA}`);
    await send(
      page,
      "請 @麥乙 看看，@沒這隻 不變。你回答時請在文字裡寫一次「@麥乙」",
    );
    await checkTag(page, ".msg-row.user", "@麥乙", idB);
    // the message names @麥乙 twice (the request and the quoted instruction)
    await expect(page.locator(".msg-row.user a.mention")).toHaveCount(2);
    await expect(page.locator(".msg-row.user")).toContainText("@沒這隻");
    await expect(page.locator(".reply a.mention").first()).toBeVisible({
      timeout: 60_000,
    });
    await checkTag(page, ".reply", "@麥乙", idB);
    // one tag in the answer's words, one in the "asked @麥乙" line: the user's
    // @麥乙 made the engine ask 麥乙 first (#449)
    await expect(
      page.locator(".reply a.mention:not(.asked-line *)").first(),
    ).toBeVisible();
    await expect(page.locator(".reply .asked-line a.mention")).toHaveCount(1);
    await shoot(page, "chat");
    const tag = page.locator(".reply a.mention").first();
    await tag.click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${idB}`));
  } finally {
    // the models are the real husky: nothing to stop
  }
});

test("a_mention_in_a_group_chat_is_a_tag", async ({ page, context }) => {
  try {
    await login(context, { bot: false });
    const idA = await makeBot(context, "群甲", ["husky"]);
    const idB = await makeBot(context, "群乙", ["husky"]);
    const g = await context.request.post("/api/bots", {
      data: { kind: "group", name: "麥群", members: [idA, idB] },
    });
    const { id } = (await g.json()) as { id: number };
    await page.goto(`/#/chat/${id}`);
    await send(
      page,
      "@群乙 請你只回一句話，內容是「好的，請 @群甲 幫忙看一下」，一個字都不要改",
    );
    await checkTag(page, ".msg-row.user", "@群乙", idB);
    await expect(page.locator(".reply a.mention").first()).toBeVisible({
      timeout: 60_000,
    });
    await checkTag(page, ".reply", "@群甲", idA);
    await shoot(page, "group");
    await page.locator(".reply a.mention").first().click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${idA}`));
  } finally {
    // the models are the real husky: nothing to stop
  }
});

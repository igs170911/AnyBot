import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

/** The accent colour tag of a Bot's name, in a message, that opens the Bot's chat. */
async function checkTag(page: Page, scope: string, name: string, id: number) {
  const tag = page.locator(`${scope} a.mention`, { hasText: name }).first();
  await expect(tag).toBeVisible();
  const look = await tag.evaluate((el) => {
    const s = getComputedStyle(el);
    return { bg: s.backgroundColor, color: s.color, radius: s.borderRadius };
  });
  expect(look.bg).not.toBe("rgba(0, 0, 0, 0)");
  expect(look.color).not.toBe(
    await page.evaluate(() => getComputedStyle(document.body).color),
  );
  expect(parseFloat(look.radius)).toBeGreaterThan(100);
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
  const a = await fakeService({ say: "交給 @麥乙 處理，`@麥乙` 不算" });
  const b = await fakeService({ say: "我是乙" });
  try {
    await login(context, { bot: false });
    const idA = await makeBot(context, "麥甲", [a]);
    const idB = await makeBot(context, "麥乙", [b]);
    await page.goto(`/#/chat/${idA}`);
    await send(page, "請 @麥乙 看看，@沒這隻 不變");
    await checkTag(page, ".msg-row.user", "@麥乙", idB);
    await expect(page.locator(".msg-row.user a.mention")).toHaveCount(1);
    await expect(page.locator(".msg-row.user")).toContainText("@沒這隻");
    await checkTag(page, ".reply", "@麥乙", idB);
    // one tag in the answer's words, one in the "asked @麥乙" line: the user's
    // @麥乙 made the engine ask 麥乙 first (#449)
    await expect(
      page.locator(".reply a.mention:not(.asked-line *)"),
    ).toHaveCount(1);
    await expect(page.locator(".reply .asked-line a.mention")).toHaveCount(1);
    await shoot(page, "chat");
    const tag = page.locator(".reply a.mention").first();
    await tag.click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${idB}`));
  } finally {
    await a.stop();
    await b.stop();
  }
});

test("a_mention_in_a_group_chat_is_a_tag", async ({ page, context }) => {
  const a = await fakeService({ say: "我是甲" });
  const b = await fakeService({ say: "我是乙，看一下 @群甲" });
  try {
    await login(context, { bot: false });
    const idA = await makeBot(context, "群甲", [a]);
    const idB = await makeBot(context, "群乙", [b]);
    const g = await context.request.post("/api/bots", {
      data: { kind: "group", name: "麥群", members: [idA, idB] },
    });
    const { id } = (await g.json()) as { id: number };
    await page.goto(`/#/chat/${id}`);
    await send(page, "@群乙 你好");
    await checkTag(page, ".msg-row.user", "@群乙", idB);
    await checkTag(page, ".reply", "@群甲", idA);
    await shoot(page, "group");
    await page.locator(".reply a.mention").first().click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${idA}`));
  } finally {
    await a.stop();
    await b.stop();
  }
});

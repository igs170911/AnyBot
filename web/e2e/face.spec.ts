import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

type Bot = { id: number; name: string; face: Record<string, unknown> };

async function newBot(page: Page, name: string) {
  await page.goto("/#/manage/bot");
  await page.getByRole("button", { name: "新 Bot" }).click();
  await page.getByRole("button", { name: "空白" }).click();
  await page.getByLabel("名字", { exact: true }).fill(name);
  await page.getByRole("button", { name: "建立" }).click();
  await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
}

const editor = (page: Page) => page.getByRole("dialog", { name: "捏臉" });

async function bots(page: Page): Promise<Bot[]> {
  const res = await page.context().request.get("/api/bots");
  return ((await res.json()) as { bots: Bot[] }).bots;
}

async function wear(page: Page, slot: string, item: string) {
  await editor(page)
    .getByRole("button", { name: new RegExp(`^${slot}`) })
    .first()
    .click();
  await editor(page)
    .getByRole("button", { name: `配件 ${item}`, exact: true })
    .click();
}

test("face_editor_wear_three_slots_recolour_save_and_reload", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await newBot(page, "阿風");
  await page.getByRole("button", { name: "捏臉" }).click();
  await expect(editor(page)).toBeVisible();

  // shape and body colour first
  await editor(page).getByRole("tab", { name: "身形" }).click();
  await editor(page).getByRole("button", { name: "形狀 squircle" }).click();
  await editor(page).getByRole("tab", { name: "顏色" }).click();
  await page.getByLabel("自訂顏色").fill("#ff2fb9");
  await editor(page).getByRole("tab", { name: "花紋" }).click();
  await editor(page).getByRole("button", { name: "花紋 滴漆" }).click();
  await editor(page).getByRole("tab", { name: "表情" }).click();
  await editor(page).getByRole("button", { name: "眼睛 酷" }).click();
  await editor(page).getByRole("button", { name: "嘴巴 露齒" }).click();

  // three slots
  await editor(page).getByRole("tab", { name: "穿搭" }).click();
  await wear(page, "頭上", "棒球帽");
  await wear(page, "臉", "方形墨鏡");
  await wear(page, "脖子", "金鍊");
  await wear(page, "手上", "滑板");
  await wear(page, "頭上", "棒球帽");

  // recolour the cap and make it a little see-through
  await page.getByRole("button", { name: "顏色 #e63946" }).click();
  await page.getByLabel("透明度", { exact: true }).fill("70");
  const face = JSON.parse(
    (await page.getByTestId("face-preview").getAttribute("data-face")) ?? "{}",
  );
  expect(face.worn.head).toMatchObject({
    item: "capback",
    c1: "#e63946",
    a: 70,
  });
  expect(Object.keys(face.worn)).toEqual(
    expect.arrayContaining(["head", "face", "neck", "hand"]),
  );
  await page.screenshot({ path: `${SCREENS}/face-editor.png` });

  await page.emulateMedia({ colorScheme: "dark" });
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${SCREENS}/face-editor-dark.png` });
  await page.emulateMedia({ colorScheme: "light" });

  await editor(page).getByRole("button", { name: "完成" }).click();
  await expect(editor(page)).toBeHidden();
  const saved = (await bots(page)).find((b) => b.name === "阿風");
  expect(saved?.face).toEqual(face);

  // after a reload the rail draws the same face
  await page.goto("/#/");
  await page.reload();
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  const svg = rail.getByRole("link", { name: "阿風" }).locator("svg").first();
  await expect(svg).toBeVisible();
  const markup = await svg.innerHTML();
  expect(markup).toContain('fill-opacity="0.7"');
  expect(markup.toLowerCase()).toContain("#e63946");
});

test("face_editor_phone_fits_and_share_code_moves_a_face", async ({
  page,
  context,
  browser,
  baseURL,
}) => {
  test.setTimeout(90_000);
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await newBot(page, "來源");
  await page.getByRole("button", { name: "捏臉" }).click();
  await editor(page).getByRole("tab", { name: "穿搭" }).click();
  await wear(page, "背後", "翅膀");
  await wear(page, "手上", "珍奶");
  await editor(page).getByRole("tab", { name: "表情" }).click();
  await editor(page).getByRole("button", { name: "眼睛 愛心" }).click();
  // an expression of its own for one state
  await editor(page).getByRole("button", { name: "想事情" }).click();
  await editor(page).getByRole("button", { name: "眼睛 暈" }).click();
  await page.screenshot({ path: `${SCREENS}/face-editor-expr.png` });
  const want = JSON.parse(
    (await page.getByTestId("face-preview").getAttribute("data-face")) ?? "{}",
  );
  expect(want.expr.think.eyes).toBe("spiral");

  // undo takes the last step back
  await editor(page).getByRole("button", { name: "復原" }).click();
  await expect(
    await page.getByTestId("face-preview").getAttribute("data-face"),
  ).not.toContain("spiral");
  await editor(page).getByRole("button", { name: "眼睛 暈" }).click();

  await editor(page).getByRole("button", { name: "分享與我的風格" }).click();
  const code = await page.getByLabel("臉代碼", { exact: true }).inputValue();
  expect(code.startsWith("ab1:")).toBe(true);
  // save it as a style, then finish
  await page.keyboard.press("Escape");
  await editor(page).getByRole("button", { name: "存成我的風格" }).click();
  await editor(page).getByRole("button", { name: "完成" }).click();
  await expect(editor(page)).toBeHidden();

  // phone: stacked and nothing sticks out sideways
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "捏臉" }).click();
  await expect(editor(page)).toBeVisible();
  await editor(page).getByRole("tab", { name: "穿搭" }).click();
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${SCREENS}/face-editor-phone.png` });
  const overflow = await editor(page).evaluate(
    (el) => el.scrollWidth - el.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
  await editor(page).getByRole("button", { name: "關閉" }).click();
  await page.setViewportSize({ width: 1440, height: 900 });

  // another Bot takes the face from its code
  await newBot(page, "目的");
  await page.getByRole("button", { name: "捏臉" }).click();
  await editor(page).getByRole("button", { name: "分享與我的風格" }).click();
  await page.getByLabel("貼上臉代碼").fill("亂寫");
  await page.getByRole("button", { name: "套用", exact: true }).click();
  await expect(page.getByText("這不是臉代碼")).toBeVisible();
  await page.getByLabel("貼上臉代碼").fill(code);
  await page.getByRole("button", { name: "套用", exact: true }).click();
  await expect(page.getByText("已套用", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await editor(page).getByRole("button", { name: "完成" }).click();
  await expect(editor(page)).toBeHidden();
  const all = await bots(page);
  const dst = all.find((b) => b.name === "目的");
  expect(dst?.face).toEqual(want);

  // a saved style can be applied to yet another Bot
  await newBot(page, "再一隻");
  await page.getByRole("button", { name: "捏臉" }).click();
  await editor(page).getByRole("button", { name: "分享與我的風格" }).click();
  await page.getByRole("button", { name: "套用 我的風格 1" }).click();
  await page.keyboard.press("Escape");
  await editor(page).getByRole("button", { name: "完成" }).click();
  await expect(editor(page)).toBeHidden();
  const third = (await bots(page)).find((b) => b.name === "再一隻");
  expect(third?.face).toEqual(want);

  // the style lives on the server: a brand-new browser (no localStorage) sees it
  const other = await browser.newContext({ baseURL });
  await login(other);
  const page2 = await other.newPage();
  await newBot(page2, "別台裝置");
  await page2.getByRole("button", { name: "捏臉" }).click();
  await editor(page2).getByRole("button", { name: "分享與我的風格" }).click();
  await expect(
    page2.getByRole("button", { name: "套用 我的風格 1" }),
  ).toBeVisible();
  await other.close();
});

test("face_gallery_and_small_sizes", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/faces");
  await expect(page.getByTestId("gal-eyes")).toBeVisible();
  await page
    .getByTestId("gal-looks")
    .screenshot({ path: `${SCREENS}/face-looks.png` });
  await page
    .getByTestId("gal-expr")
    .screenshot({ path: `${SCREENS}/face-expressions.png` });
  await page
    .getByTestId("gal-items")
    .screenshot({ path: `${SCREENS}/face-items.png` });

  // layered faces in the rail and the chat at their normal size
  const looks = [
    [
      "街頭",
      {
        shape: "squircle",
        accessory: null,
        color: "#ff2fb9",
        eyes: "cool",
        mouth: "grin",
        pattern: { kind: "drip" },
        worn: {
          head: { item: "capback" },
          face: { item: "shades" },
          neck: { item: "chain" },
          hand: { item: "skate" },
        },
      },
    ],
    [
      "半透明",
      {
        shape: "blob",
        accessory: null,
        color: "#00e5ff",
        alpha: 55,
        eyes: "happy",
        mouth: "cat",
        worn: { head: { item: "pom", c1: "#ff2fb9" }, hand: { item: "boba" } },
      },
    ],
    [
      "天使",
      {
        shape: "gem",
        accessory: null,
        color: "#e9e4ff",
        eyes: "heart",
        mouth: "smile",
        pattern: { kind: "holo" },
        worn: { back: { item: "wings" } },
      },
    ],
    ["舊臉", { shape: "cat", accessory: "crown", color: "#7fc8ff" }],
  ] as const;
  let first = 0;
  for (const [name, face] of looks) {
    const r = await context.request.post("/api/bots", { data: { name } });
    const { id } = (await r.json()) as { id: number };
    await context.request.put(`/api/bots/${id}`, {
      data: { face, pinned: true },
    });
    first ||= id;
  }
  await page.goto(`/#/chat/${first}`);
  await expect(page.getByRole("navigation", { name: "側邊欄" })).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SCREENS}/face-small.png` });
});

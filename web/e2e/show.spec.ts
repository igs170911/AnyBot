import { mkdirSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import { allowAsked } from "./toolbarHelpers";

/**
 * The person shows the Bot a job once in its browser (a real one): the steps are written down in the words of the page,
 * also from inside a frame and a component, without the password; the draft made of them is changed and kept.
 */

const DIR = `${SCREENS}/show`;
const NAME = "e2e 匯出訂單";

const PAGES: Record<string, string> = {
  "/": `<!doctype html><meta charset="utf-8"><title>訂單後台</title>
<style>body{font:16px sans-serif;margin:0}body>*{position:absolute;box-sizing:border-box;height:40px;width:300px;left:20px}</style>
<label style="top:20px">店名 <input name="shop"></label>
<label style="top:80px">密碼 <input type="password" id="pw"></label>
<div style="top:140px;border:1px solid" contenteditable aria-label="備註">原本的字</div>
<iframe style="top:200px" src="/frame"></iframe>
<x-pick style="top:260px"></x-pick>
<button style="top:320px" onclick="document.title='匯出好了'">匯出訂單</button>
<script>
customElements.define("x-pick", class extends HTMLElement {
  connectedCallback() {
    this.attachShadow({ mode: "open" }).innerHTML =
      '<button style="width:300px;height:40px">上週</button>';
  }
});
</script>`,
  "/frame": `<!doctype html><meta charset="utf-8"><style>body{margin:0}</style>
<button style="width:280px;height:36px">選日期</button>`,
};

async function site() {
  const server = createServer((req, res) => {
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(PAGES[req.url ?? "/"] ?? "");
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/`,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

/** Click the picture over page pixel (`x`, `y`). */
async function press(page: Page, x: number, y: number) {
  const shot = page.getByRole("img", { name: /瀏覽器現在的畫面/ });
  const w = Number(await shot.getAttribute("width"));
  const h = Number(await shot.getAttribute("height"));
  const box = await shot.boundingBox();
  if (!box || !w || !h) throw new Error("no picture");
  await page.mouse.click(
    box.x + (box.width * x) / w,
    box.y + (box.height * y) / h,
  );
}

test("a job shown once in the Bot's browser becomes a skill to read, change and keep", async ({
  page,
  context,
}) => {
  test.setTimeout(150_000);
  mkdirSync(DIR, { recursive: true });
  await page.setViewportSize({ width: 1440, height: 900 });
  const s = await site();
  let asked = "";
  const svc = await loopService(
    (_seen, n): Move =>
      n === 0
        ? { call: [{ name: "browser", args: { action: "open", url: s.url } }] }
        : { say: "開好了，請示範給我看。" },
    {
      shown: (seen) => {
        asked = seen.user;
        return JSON.stringify({
          name: NAME,
          description: "訂單後台：要匯出訂單時用",
          instructions: "## 步驟\n1. 按「匯出訂單」",
        });
      },
    },
  );
  await login(context);
  const bot = await loopBot(context, "ShowMe", svc);
  let skill: number | undefined;
  try {
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("打開訂單後台，我教你怎麼匯出");
    await page.getByLabel("訊息").press("Enter");
    await allowAsked(page);
    await expect(
      page.getByRole("main").getByText("開好了，請示範給我看。"),
    ).toBeVisible();
    await page
      .locator(".top")
      .getByRole("button", { name: "Bot 的畫面" })
      .click();
    // the Bot's own tab closed with its turn: showing opens one, on the page the Bot was on
    await expect(page.getByText(/Bot 現在沒開網頁/)).toBeVisible();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/start-1440.png`,
    });
    await page.getByRole("button", { name: "示範給 Bot 看" }).click();
    await expect(page.getByText("正在記下你的示範：0 步")).toBeVisible();
    await expect(
      page.getByRole("img", { name: /瀏覽器現在的畫面/ }),
    ).toBeVisible({ timeout: 15_000 });
    await expect(page.getByText("訂單後台").first()).toBeVisible();

    await press(page, 150, 30);
    await page.keyboard.type("小明的店x");
    await page.keyboard.press("Backspace");
    await press(page, 150, 90);
    await page.keyboard.type("hunter2");
    await press(page, 300, 160);
    await page.keyboard.press("End");
    await page.keyboard.type("加急");
    await press(page, 100, 218);
    await press(page, 100, 280);
    await press(page, 100, 340);
    await expect(page.getByText("正在記下你的示範：9 步")).toBeVisible();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/showing-1440.png`,
    });

    await page.getByRole("button", { name: "示範好了" }).click();
    const teach = page.getByRole("dialog", { name: "教 Bot 這件事" });
    await expect(teach.locator(".ui-list-title")).toHaveText([
      "點「店名」",
      "在「店名」填「小明的店」",
      "點「密碼」",
      "在「密碼」打字（內容沒有記下）",
      "點「備註」",
      "在「備註」填「原本的字加急」",
      "點「選日期」",
      "點「上週」",
      "點「匯出訂單」",
    ]);
    await teach.getByLabel("這是在做什麼").fill("匯出上週的訂單");
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/steps-1440.png`,
    });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/steps-390.png`,
    });
    await page.setViewportSize({ width: 1440, height: 900 });
    await teach.getByRole("button", { name: "拿掉：點「選日期」" }).click();
    await teach.getByRole("button", { name: "寫成技能" }).click();

    const card = page.getByRole("dialog", { name: NAME });
    await expect(card).toBeVisible();
    expect(asked).toContain("匯出上週的訂單");
    expect(asked).toContain("小明的店");
    expect(asked).not.toContain("hunter2");
    expect(asked).not.toContain("選日期");
    await card.getByRole("button", { name: "先改 SKILL.md 再存" }).click();
    const md = card.getByRole("textbox");
    await expect(md).toHaveValue(/按「匯出訂單」/);
    await md.fill(`${await md.inputValue()}2. 等標題變成「匯出好了」\n`);
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/draft-1440.png`,
    });
    await card.locator(".actions .btn.primary").click();
    await expect(card).toBeHidden();
    const all = (await (await context.request.get("/api/skills")).json()) as {
      skills: { id: number; name: string }[];
    };
    skill = all.skills.find((x) => x.name === NAME)?.id;
    expect(skill).toBeDefined();
    // the person still drives, and nothing is written down any more
    await expect(page.getByText("你在操作", { exact: true })).toBeVisible();
    await expect(
      page.getByRole("button", { name: "示範給 Bot 看" }),
    ).toBeVisible();
    await page.screenshot({
      animations: "disabled",
      path: `${DIR}/after-1440.png`,
    });
    await page
      .locator(".ui-drawer-foot")
      .getByRole("button", { name: "交還給 Bot" })
      .click();
    // the tab was the person's: it closes with them
    await expect(page.getByText(/Bot 現在沒開網頁/)).toBeVisible();
  } finally {
    if (skill !== undefined)
      await context.request.delete(`/api/skills/${skill}`);
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
    await s.stop();
  }
});

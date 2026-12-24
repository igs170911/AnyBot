import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { fakeService, PASSWORD, SCREENS, startServer } from "./helpers";

const selected = (page: Page, box: string) =>
  page.locator(box).evaluate((el) => {
    const b = el as HTMLTextAreaElement;
    return b.value.slice(b.selectionStart, b.selectionEnd);
  });

/** Someone new, on a phone in the dark: from the empty folder to the first answer, with a service that is not there for real (setup.spec.ts has the real one). */
test("someone_new_gets_to_an_answer_without_knowing_any_of_the_words", async ({
  browser,
}) => {
  const dir = path.resolve(import.meta.dirname, "../../target/e2e-first-use");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const svc = await fakeService({ hold: true });
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 390, height: 844 },
    colorScheme: "dark",
  });
  const page = await ctx.newPage();
  const shot = (name: string) =>
    page.screenshot({ path: `${SCREENS}/first-use-${name}.png` });
  try {
    await page.goto("/");
    await page.getByLabel("密碼", { exact: true }).fill(PASSWORD);
    await page.getByLabel("再輸入一次").fill(PASSWORD);
    await page.getByRole("button", { name: "設定" }).click();

    // a pasted key says whose it is
    await page.getByRole("button", { name: /雲端 AI/ }).click();
    await page.getByLabel("金鑰").fill("sk-ant-e2e");
    await expect(page.getByRole("radio", { name: "Claude" })).toBeChecked();
    await page.getByLabel("金鑰").fill("sk-proj-e2e");
    await expect(page.getByRole("radio", { name: "OpenAI" })).toBeChecked();
    await page.getByRole("button", { name: "換一個網址" }).click();
    await page.getByLabel("網址").fill(svc.url);
    await shot("model");
    await page.getByRole("button", { name: "下一步" }).click();

    // the one already chosen can be started as it is, without scrolling
    const start = page.getByRole("button", { name: "開始聊天" });
    await expect(start).toBeInViewport({ ratio: 1 });
    await shot("bot");
    await start.click();
    await page.getByRole("button", { name: "稍後再抄" }).click();
    await expect(
      page.getByRole("heading", { name: "嗨，我是小幫手" }),
    ).toBeVisible();

    // a suggestion that needs a word waits in the box
    await page.getByRole("button", { name: /幫我想三個/ }).click();
    await expect
      .poll(() => selected(page, ".composer textarea"))
      .toBe("週末去哪裡玩");
    await page.getByLabel("訊息").fill("");

    // with nothing going on, 「現在」 offers ideas and keeps the key in mind
    await page.goto("/#/now");
    await expect(page.getByText("還原金鑰還沒抄下來")).toBeVisible();
    await shot("now");
    await page.getByRole("button", { name: /排一趟行程/ }).click();
    await expect
      .poll(() => selected(page, ".now-ask textarea"))
      .toBe("台南兩天一夜");
    await shot("idea");
    await page.getByRole("textbox", { name: "要做什麼？" }).fill("慢慢想");
    await page.getByRole("button", { name: "開始", exact: true }).click();

    // something moves where the answer will be, then the answer takes its place
    await expect(page.locator(".reply")).toBeVisible();
    await expect.poll(() => svc.asked.length).toBe(1);
    svc.release();
    await expect(page.locator(".reply .text")).toContainText("收尾");
    await expect(page.locator(".reply-wait")).toHaveCount(0);
  } finally {
    await ctx.close();
    await svc.stop();
    await server.stop();
  }
});

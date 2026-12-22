import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** 能做什麼 on a Bot's page: each level turns the tools on and says what the Bot may do without asking. */

const DIR = path.join(SCREENS, "ability");
const card = (page: Page) => page.getByRole("region", { name: "權限核准" });
const levels = (page: Page, what: string) =>
  page.getByRole("group", { name: `${what} 權限`, exact: true });

/** Pick a level, and wait until the server has it. */
async function choose(page: Page, what: string, level: string) {
  await levels(page, what).getByText(level, { exact: true }).click();
  await expect(page.getByText(`${what}已改為「${level}」`)).toBeVisible();
  await expect(levels(page, what).getByLabel(level)).toBeChecked();
}

test("a Bot may do what its level says, and asks for the rest", async ({
  page,
  context,
}) => {
  mkdirSync(DIR, { recursive: true });
  await page.setViewportSize({ width: 1440, height: 900 });
  const work = path.resolve(
    import.meta.dirname,
    `../../target/e2e-work-ability-${Date.now()}`,
  );
  mkdirSync(work, { recursive: true });
  // the model writes the file it is told to, then answers
  let write: string | null = null;
  const svc = await loopService((): Move => {
    if (write === null) return { say: "寫好了。" };
    const args = { path: write, old_text: "", new_text: "你好" };
    write = null;
    return { call: [{ name: "edit_file", args }] };
  });
  await login(context);
  const bot = await loopBot(context, "能力甲", svc, { "bot.work_dir": work });
  const ask = async (file: string) => {
    write = file;
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill(`寫 ${file}`);
    await page.getByLabel("訊息").press("Enter");
  };
  const setUp = () => page.goto(`/#/manage/bot/${bot}`);
  const files = page.getByRole("switch", { name: "檔案與指令", exact: true });

  try {
    // off, as every new Bot is: the tool is not even offered to the model
    await setUp();
    await expect(levels(page, "檔案與指令").getByLabel("關閉")).toBeChecked();
    await expect(files).toHaveAttribute("aria-checked", "false");

    // 唯讀 turns the tool on with it; writing asks first
    await choose(page, "檔案與指令", "唯讀");
    await expect(files).toHaveAttribute("aria-checked", "true");
    await page.screenshot({ path: `${DIR}/read-1440.png` });
    await page.reload();
    await expect(levels(page, "檔案與指令").getByLabel("唯讀")).toBeChecked();
    await ask("a.txt");
    await expect(card(page)).toContainText("a.txt");
    expect(existsSync(path.join(work, "a.txt"))).toBe(false);
    await page.screenshot({ path: `${DIR}/read-asks-1440.png` });
    await card(page).getByRole("button", { name: "這次拒絕" }).click();
    await expect(answerNow(page)).toContainText("寫好了");
    expect(existsSync(path.join(work, "a.txt"))).toBe(false);

    // 工作區: writes in its own folder without asking, but nowhere else
    await setUp();
    await choose(page, "檔案與指令", "工作區");
    await ask("b.txt");
    await expect.poll(() => existsSync(path.join(work, "b.txt"))).toBe(true);
    expect(readFileSync(path.join(work, "b.txt"), "utf8")).toContain("你好");
    await expect(card(page)).toHaveCount(0);
    const outside = `${work}-outside.txt`;
    await ask(outside);
    await expect(card(page)).toContainText("-outside.txt");
    await card(page).getByRole("button", { name: "這次拒絕" }).click();
    await expect(card(page)).toHaveCount(0);
    expect(existsSync(outside)).toBe(false);
    expect(svc.seen.at(-1)?.tools).toContain("edit_file");

    // 關閉 takes the tools away again; the browser has levels of its own
    await setUp();
    await choose(page, "檔案與指令", "關閉");
    await expect(files).toHaveAttribute("aria-checked", "false");
    await choose(page, "瀏覽器", "唯讀");
    const before = svc.seen.length;
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("你好");
    await page.getByLabel("訊息").press("Enter");
    await expect.poll(() => svc.seen.length).toBeGreaterThan(before);
    const offered = svc.seen.at(-1)?.tools ?? [];
    expect(offered).toContain("browser");
    expect(offered).not.toContain("edit_file");
    expect(offered).not.toContain("shell");
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    rmSync(work, { recursive: true, force: true });
    await svc.stop();
  }
});

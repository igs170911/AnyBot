import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** 「寫程式」 with less asking: helpers look and work side by side, the project's own types are checked, and a command no rule knows runs shut in the project. */

const ROOT = path.resolve(import.meta.dirname, "../..");
const DIR = path.join(ROOT, "target/e2e-code-helpers");
const APP = path.join(DIR, "bill");

const FILES = {
  "src/tax.ts": "export const tax = (n: number): number => n * 0.5;\n",
  "src/bill.ts":
    'import { tax } from "./tax";\n\nexport const total = (n: number): number => n + tax(n);\n',
  "tools/count.sh": "ls src | wc -l | tr -d ' ' > count.txt; cat count.txt\n",
  "tsconfig.json":
    '{ "compilerOptions": { "strict": true, "noEmit": true, "types": [] }, "include": ["src"] }',
  ".gitignore": "node_modules\n",
};

const git = (...args: string[]) =>
  execFileSync("git", args, { cwd: APP, encoding: "utf8" }).trim();

test.beforeEach(() => {
  rmSync(DIR, { recursive: true, force: true });
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(path.dirname(path.join(APP, name)), { recursive: true });
    writeFileSync(path.join(APP, name), text);
  }
  mkdirSync(path.join(APP, "node_modules/.bin"), { recursive: true });
  symlinkSync(
    path.join(ROOT, "web/node_modules/.bin/tsc"),
    path.join(APP, "node_modules/.bin/tsc"),
  );
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Tester");
  git("config", "user.email", "tester@example.com");
  git("add", ".");
  git("commit", "-qm", "first");
});
test.afterAll(() => rmSync(DIR, { recursive: true, force: true }));

const call = (name: string, args: unknown) => ({ call: [{ name, args }] });
const taxTo = (old_text: string, new_text: string) =>
  call("edit_file", { path: "src/tax.ts", old_text, new_text });

function helper(s: Seen) {
  if (s.user.includes("找出誰用到")) {
    // it was not offered; the engine refuses it all the same
    if (s.results === 0)
      return call("shell", { command: "touch looked-only.txt" });
    if (s.results === 1) return call("read_file", { path: "src/bill.ts" });
    return { say: "只有 src/bill.ts:3 的 total 用到 tax。" };
  }
  if (s.results === 0)
    return call("edit_file", {
      path: "src/label.ts",
      old_text: "",
      new_text: 'export const label = (n: number): string => n + " 元";\n',
    });
  if (s.results === 1) return call("read_file", { path: "src/label.ts" });
  return { say: "加好了 src/label.ts:1，讀過確認。" };
}

function works(s: Seen) {
  if (s.user.includes("你是分身")) return helper(s);
  const ask = (question: string, work?: boolean) => ({
    name: "ask_bot",
    args: { bot: "自己", question, work },
  });
  if (s.results === 0)
    return {
      call: [
        ask("找出誰用到 tax\n回報路徑和行號"),
        ask("新增 src/label.ts：label(n) 回傳「n 元」", true),
      ],
    };
  if (s.results === 2) return call("read_file", { path: "src/tax.ts" });
  // the wrong type on purpose: only bill.ts shows it
  if (s.results === 3)
    return taxTo("number => n * 0.5", "string => String(n * 0.05)");
  if (s.results === 4 && s.user.includes("自動檢查"))
    return taxTo("string => String(n * 0.05)", "number => n * 0.05");
  // it says so too early: the check sends it back
  if (s.results === 4) return { say: "稅率改好了。" };
  if (s.results === 5) return call("shell", { command: "sh tools/count.sh" });
  return {
    say: "稅率改成 5% 了（src/tax.ts:1），只有 src/bill.ts:3 用到它。也加了 src/label.ts。型別檢查通過。",
  };
}

const shot = (page: Page, name: string) =>
  page.screenshot({
    path: path.join(SCREENS, `${name}.png`),
    animations: "disabled",
  });

// INV-help-1, INV-help-2, INV-type-1, INV-box-1
test("helpers work side by side, a type error is mended and nobody is asked for anything", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await loopService(works);
  const bot = await loopBot(context, "工程師", svc);
  try {
    const may = await context.request.put("/api/gate/capabilities", {
      data: { bot, capability: "files", level: "develop" },
    });
    expect(may.ok()).toBe(true);
    const made = await context.request.post(`/api/bots/${bot}/threads`, {
      data: { project: APP },
    });
    const { id } = (await made.json()) as { id: number };
    // the person is in the middle of something
    writeFileSync(path.join(APP, "notes.txt"), "mine\n");
    await page.goto(`/#/chat/${bot}/${id}`);
    await page.locator(".composer textarea").fill("稅率打錯了，改成 5%");
    await page.keyboard.press("Enter");
    await expect(answerNow(page)).toContainText("型別檢查通過", {
      timeout: 60_000,
    });
    await expect(page.getByRole("region", { name: "權限核准" })).toHaveCount(0);

    const read = (f: string) => readFileSync(path.join(APP, f), "utf8");
    expect(read("src/tax.ts")).toContain("number => n * 0.05");
    expect(read("src/label.ts")).toContain("元");
    expect(read("count.txt")).toBe("3\n");
    expect(read("notes.txt")).toBe("mine\n");
    expect(existsSync(path.join(APP, "looked-only.txt"))).toBe(false);
    expect(git("worktree", "list").split("\n")).toHaveLength(1);
    expect(git("branch", "--list")).toBe("* main");
    const told = svc.seen.find((s) => s.user.includes("自動檢查"));
    expect(told?.user).toContain("src/bill.ts");
    const looked = svc.seen.find((s) => s.user.includes("找出誰用到"));
    expect(looked?.tools).not.toContain("edit_file");
    await shot(page, "code-helpers");

    // what a helper did can be read, and does not fill the list of conversations
    await page.getByText("找出誰用到 tax").first().click();
    await expect(answerNow(page)).toContainText("src/bill.ts:3");
    await shot(page, "code-helpers-its-chat");
    await page.goto("/#/code");
    const project = page.locator("section", { hasText: "bill" });
    await expect(project.locator(".ui-list-row")).toHaveCount(1);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/chat/${bot}/${id}`);
    await expect(answerNow(page)).toContainText("型別檢查通過");
    await expect(answerNow(page)).not.toContainText("稅率改好了");
    const over = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(over).toBeLessThanOrEqual(0);
    await shot(page, "code-helpers-phone");
  } finally {
    await svc.stop();
    await context.request.delete(`/api/bots/${bot}`);
  }
});

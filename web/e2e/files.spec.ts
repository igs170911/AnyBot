import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The file and command tools: what the Bot does shows in the steps. */

const WORK = path.resolve(import.meta.dirname, "../../target/e2e-work");

function workFolder(name: string): string {
  const dir = path.join(WORK, `${name}-${Date.now()}`);
  mkdirSync(dir, { recursive: true });
  return dir;
}

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

async function openSteps(page: Page) {
  await page.locator(".reply .text").first().hover();
  await page.locator(".msg-row:not(.user) .msg-more").first().click();
  await page.getByRole("menuitem", { name: /顯示步驟/ }).click();
}

// These check what the tools do; asking first is covered in gate.spec.ts,
// so the Bot runs commands without the approval card here.
const filesOn = (dir: string) => ({
  "bot.tools.files": true,
  "bot.work_dir": dir,
  "bot.permission_mode": "allow_all",
});

test("write a file, list the folder and read it back", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const dir = workFolder("rw");
  const svc = await loopService((s): Move => {
    if (s.results === 0)
      return {
        call: [
          {
            name: "edit_file",
            args: {
              path: "notes/hello.txt",
              old_text: "",
              new_text: "hello from the bot\nsecond line\n",
            },
          },
          { name: "list_dir", args: { path: "notes" } },
          { name: "read_file", args: { path: "notes/hello.txt" } },
        ],
        say: "我來寫一個檔案。",
      };
    return { say: "寫好了，也讀回來了。" };
  });
  await login(context);
  const bot = await loopBot(context, "檔案Bot", svc, filesOn(dir));
  await page.goto(`/#/chat/${bot}`);
  await say(page, "寫一個 hello");
  await expect(page.locator(".reply .text").last()).toContainText("寫好了");
  expect(readFileSync(path.join(dir, "notes/hello.txt"), "utf8")).toBe(
    "hello from the bot\nsecond line\n",
  );
  // the model saw the file's lines with numbers
  expect(svc.seen[1]?.toolOut).toContain("hello from the bot");
  expect(svc.seen[0]?.tools).toEqual(
    expect.arrayContaining(["read_file", "edit_file", "shell", "terminal"]),
  );
  await openSteps(page);
  await expect(page.locator(".step-line")).toHaveCount(3);
  await page.locator(".step-line").nth(2).click();
  await expect(page.locator(".step-result")).toContainText("second line");
  await page.screenshot({ path: `${SCREENS}/tools-files.png` });
  await svc.stop();
});

// FR-files-19
test("an edit shows what changed as a diff", async ({ page, context }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const dir = workFolder("diff");
  writeFileSync(
    path.join(dir, "app.txt"),
    "title: old\nkeep this\nname: alpha\nend\n",
  );
  const svc = await loopService(
    (s): Move =>
      s.results === 0
        ? {
            call: [
              {
                name: "edit_file",
                args: {
                  path: "app.txt",
                  old_text: "name: alpha",
                  new_text: "name: beta\nnote: added",
                },
              },
            ],
          }
        : { say: "改好了。" },
  );
  await login(context);
  const bot = await loopBot(context, "差異Bot", svc, filesOn(dir));
  await page.goto(`/#/chat/${bot}`);
  await say(page, "改名字");
  await expect(page.locator(".reply .text").last()).toContainText("改好了");
  await openSteps(page);
  await page.locator(".step-line").click();
  const diff = page.locator(".step-diff");
  await expect(diff).toContainText("app.txt");
  await expect(diff.locator(".diff-line.diff-del")).toContainText(
    "name: alpha",
  );
  await expect(diff.locator(".diff-line.diff-add").first()).toContainText(
    "name: beta",
  );
  await page.screenshot({ path: `${SCREENS}/tools-diff.png` });
  await svc.stop();
});

test("a command's output shows in the steps", async ({ page, context }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const dir = workFolder("sh");
  const svc = await loopService(
    (s): Move =>
      s.results === 0
        ? {
            call: [
              {
                name: "shell",
                args: { command: "echo working in $(basename $PWD); seq 1 5" },
              },
            ],
          }
        : { say: "指令跑完了。" },
  );
  await login(context);
  const bot = await loopBot(context, "指令Bot", svc, filesOn(dir));
  await page.goto(`/#/chat/${bot}`);
  await say(page, "跑一個指令");
  await expect(page.locator(".reply .text").last()).toContainText("跑完了");
  expect(svc.seen[1]?.toolOut).toContain("working in sh-");
  await openSteps(page);
  await page.locator(".step-line").click();
  await expect(page.locator(".step-result")).toContainText("working in sh-");
  await page.screenshot({ path: `${SCREENS}/tools-shell.png` });
  await svc.stop();
});

// FR-files-7
test("output shows while the command runs, and stop ends its processes", async ({
  page,
  context,
}) => {
  const dir = workFolder("stop");
  const svc = await loopService(
    (s): Move =>
      s.results === 0
        ? {
            call: [
              {
                name: "shell",
                args: {
                  command:
                    "echo started; (sleep 300 & echo $! > child.pid; wait) & echo $$ > shell.pid; sleep 1; echo still-here; wait",
                  timeout: 600,
                },
              },
            ],
          }
        : { say: "不該到這裡" },
  );
  await login(context);
  const bot = await loopBot(context, "停止指令", svc, filesOn(dir));
  await page.goto(`/#/chat/${bot}`);
  await say(page, "跑很久的指令");
  await expect(page.locator(".mood")).toContainText(
    "正在執行指令：echo started",
  );
  // the steps stay folded; unfolding them and opening the line follows the output
  await expect(page.locator(".step-line")).toHaveCount(0);
  await page.locator(".steps-line").click();
  await page.locator(".step-line").click();
  await expect(page.locator(".step-result[data-live]")).toContainText(
    "started",
  );
  await expect(page.locator(".step-result[data-live]")).toContainText(
    "still-here",
    { timeout: 10_000 },
  );
  const child = Number(readFileSync(path.join(dir, "child.pid"), "utf8"));
  expect(existsSync(`/proc/${child}`)).toBe(true);
  await page.getByRole("button", { name: "停止", exact: true }).click();
  await expect(page.locator(".reply .meta")).toContainText("已停止");
  await expect
    .poll(() => existsSync(`/proc/${child}`), { timeout: 2500 })
    .toBe(false);
  expect(svc.seen).toHaveLength(1);
  await svc.stop();
  await context.request.delete(`/api/bots/${bot}`);
});

test("a command's output on a phone", async ({ page, context }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const dir = workFolder("phone");
  const svc = await loopService(
    (s): Move =>
      s.results === 0
        ? {
            call: [
              {
                name: "shell",
                args: { command: "echo on the phone; seq 1 3" },
              },
            ],
          }
        : { say: "指令跑完了。" },
  );
  await login(context);
  const bot = await loopBot(context, "手機指令", svc, filesOn(dir));
  await page.goto(`/#/chat/${bot}`);
  await say(page, "跑一個指令");
  await expect(page.locator(".reply .text").last()).toContainText("跑完了");
  await openSteps(page);
  await page.locator(".step-line").click();
  await expect(page.locator(".step-result")).toContainText("on the phone");
  await page.screenshot({ path: `${SCREENS}/tools-phone.png` });
  await svc.stop();
});

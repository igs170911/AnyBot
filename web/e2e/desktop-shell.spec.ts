import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, SCREENS } from "./helpers";

// real husky answers can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

/**
 * The desktop shell (#250) puts `window.anybotShell` on the host's page; here a
 * stand-in records the notes. A real turn ends on the server → `push.notice`
 * on the event stream → the page hands it to the shell, unless that
 * conversation is in view.
 */
async function fakeShell(page: Page) {
  await page.addInitScript(() => {
    const w = window as unknown as {
      __shellNotes: unknown[];
      __vis: string;
      anybotShell: unknown;
    };
    w.__shellNotes = [];
    w.__vis = "visible";
    w.anybotShell = {
      notify: (note: unknown) => {
        w.__shellNotes.push(note);
        return Promise.resolve();
      },
    };
    Object.defineProperty(document, "visibilityState", { get: () => w.__vis });
  });
}

const notes = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { __shellNotes: unknown[] }).__shellNotes,
  );

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

test("in_the_desktop_shell_a_finished_reply_becomes_a_system_notification_unless_in_view", async ({
  page,
  context,
}) => {
  await login(context);
  const bot = await makeBot(context, "桌面殼小研", ["husky"]);
  await fakeShell(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`/#/chat/${bot}`);
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
  const url = new URL(page.url()).hash;

  // the 「通知」 dialog says the app does it: no https, nothing to switch
  await page.getByRole("button", { name: "你", exact: true }).first().click();
  await page.getByRole("menuitem", { name: /通知/ }).click();
  const dialog = page.getByRole("dialog", { name: "通知" });
  await expect(dialog.getByText(/桌面 App 直接跳系統通知/)).toBeVisible();
  await expect(
    dialog.getByRole("switch", { name: "在這台裝置跳系統通知" }),
  ).toHaveAttribute("aria-checked", "true");
  await page.screenshot({ path: `${SCREENS}/desktop-shell-notify.png` });
  await dialog.getByRole("button", { name: /送一則測試通知/ }).click();
  await expect
    .poll(async () => (await notes(page)).length, { timeout: 5_000 })
    .toBe(1);
  await dialog.getByRole("button", { name: "關閉" }).click();

  // looking at the conversation: the reply needs no notification
  await say(page, "第一則，請用一句話回");
  await expect(page.locator(".reply .text").last()).not.toHaveText("", {
    timeout: 60_000,
  });
  await expect(
    page.getByRole("button", { name: "停止", exact: true }),
  ).toHaveCount(0, { timeout: 60_000 });
  await page.waitForTimeout(1000);
  expect(await notes(page)).toHaveLength(1);

  // the window is hidden: the finished reply pops a notification that opens it
  await page.evaluate(() => {
    (window as unknown as { __vis: string }).__vis = "hidden";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await say(page, "第二則，請用一句話回");
  await expect
    .poll(async () => (await notes(page)).length, { timeout: 90_000 })
    .toBe(2);
  const [, note] = (await notes(page)) as {
    title: string;
    body: string;
    url: string;
  }[];
  expect(note?.title).toBe("桌面殼小研");
  expect(note?.url).toBe(url);
  expect(note?.body).not.toBe("");
});

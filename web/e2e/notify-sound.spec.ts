import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, SCREENS } from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

/** The chime: a finished reply sounds in front and in a background tab; 試聽 on 管理 › 系統 › 通知 plays it; its switch mutes it. */

/** The page's audio is replaced by one that counts notes (a chime is two). */
async function stubAudio(page: Page) {
  await page.addInitScript(() => {
    const w = window as unknown as { __notes: number; __vis: string };
    w.__notes = 0;
    w.__vis = "visible";
    class FakeAudio {
      state = "running";
      currentTime = 0;
      destination = {};
      resume() {
        return Promise.resolve();
      }
      createGain() {
        const node = {
          gain: {
            setValueAtTime: () => {},
            exponentialRampToValueAtTime: () => {},
          },
          connect: () => node,
        };
        return node;
      }
      createOscillator() {
        return {
          type: "",
          frequency: { value: 0 },
          connect: (n: unknown) => n,
          start: () => {
            w.__notes += 1;
          },
          stop: () => {},
        };
      }
    }
    (window as unknown as { AudioContext: unknown }).AudioContext = FakeAudio;
    Object.defineProperty(document, "visibilityState", { get: () => w.__vis });
    Object.defineProperty(document, "hidden", {
      get: () => w.__vis === "hidden",
    });
  });
}

const notes = (page: Page) =>
  page.evaluate(() => (window as unknown as { __notes: number }).__notes);

const setVisible = (page: Page, v: "visible" | "hidden") =>
  page.evaluate((state) => {
    (window as unknown as { __vis: string }).__vis = state;
    document.dispatchEvent(new Event("visibilitychange"));
  }, v);

/** The one sound switch, 管理 › 系統 › 通知 › 提示音, flipped without reloading, then back to the chat. */
async function flipSound(page: Page) {
  await page.evaluate(() => {
    location.hash = "#/manage/system";
  });
  await page.getByRole("switch", { name: "提示音" }).click();
  await page.evaluate(() => history.back());
  await expect(page.getByLabel("訊息")).toBeVisible();
}

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};

// FR-set-16
test("a_reply_chimes_in_front_and_in_a_hidden_tab_and_the_switch_mutes_it", async ({
  page,
  context,
}) => {
  try {
    await login(context);
    const bot = await makeBot(context, "提示音小研", ["husky"]);
    await stubAudio(page);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);

    // nothing sounds before the person has touched the page; typing is the first touch
    await say(page, "第一則，請用一句話回");
    await expect(page.locator(".reply")).toHaveCount(1);
    await expect(page.locator(".reply .text").last()).not.toHaveText("", {
      timeout: 60_000,
    });
    // not a note for every streamed piece: one chime is two notes
    await expect.poll(() => notes(page), { timeout: 60_000 }).toBe(2);

    // in a background tab it sounds too, and the title counts
    await page.waitForTimeout(1100);
    await setVisible(page, "hidden");
    await say(page, "第二則，請用一句話回");
    await expect(page.locator(".reply")).toHaveCount(2);
    await expect.poll(() => notes(page), { timeout: 60_000 }).toBe(4);
    await expect(page).toHaveTitle(/^\(1\) .+ · .+$/);
    await setVisible(page, "visible");

    // the 提示音 switch on 管理 › 系統 mutes it
    await flipSound(page);
    await page.waitForTimeout(1100);
    await say(page, "第三則，請用一句話回");
    await expect(page.locator(".reply")).toHaveCount(3);
    await expect(
      page.getByRole("button", { name: "停止", exact: true }),
    ).toHaveCount(0, {
      timeout: 60_000,
    });
    await page.waitForTimeout(500);
    expect(await notes(page)).toBe(4);
  } finally {
    // the model is the real husky: nothing to stop
  }
});

test("the_notify_card_has_a_preview_button_that_plays_the_chime", async ({
  page,
  context,
}) => {
  await login(context);
  await stubAudio(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/#/manage/system");
  const preview = page.getByRole("button", { name: "試聽提示音" });
  await expect(preview).toBeVisible();
  await expect(preview).toContainText("試聽");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SCREENS}/notify-sound.png` });
  expect(await notes(page)).toBe(0);
  await preview.click();
  await expect.poll(() => notes(page), { timeout: 60_000 }).toBe(2);
  // the switch is on by default and sits beside it; the dialog has none of its own
  await expect(page.getByRole("switch", { name: "提示音" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "通知" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("button", { name: "試聽提示音" })).toHaveCount(
    0,
  );
  await dialog.getByRole("button", { name: "關閉" }).click();
  // on a phone the button is still there and in the window
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload();
  await expect(preview).toBeVisible();
  const box = await preview.boundingBox();
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(390);
});

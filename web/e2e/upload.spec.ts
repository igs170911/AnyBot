import { rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { grokBot, login, makeBot, SCREENS, seeHow } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const box = (page: Page) => page.getByLabel("訊息");

const PNG =
  "iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAIAAAD8GO2jAAAAKElEQVR4nO3NsQ0AAAzCMP5/un0CNkuZ41wybXsHAAAAAAAAAAAAxR4yw/wuPL6QkAAAAABJRU5ErkJggg==";

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

// FR-chat-7
test("paperclip_attaches_and_sends", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "附甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "附甲");
    await page.getByTestId("file-input").setInputFiles({
      name: "筆記.txt",
      mimeType: "text/plain",
      buffer: Buffer.from("附件裡的字 ABC123"),
    });
    const chip = page.locator(".chips .file-card");
    await expect(chip).toContainText("筆記.txt");
    await expect(chip).toContainText("B");
    await box(page).fill("附件裡有一串英數代碼，請只把那串代碼回給我");
    await page.screenshot({ path: `${SCREENS}/attach-chip.png` });
    await box(page).press("Enter");
    await expect(page.locator(".msg-row.user .file-card")).toContainText(
      "筆記.txt",
    );
    await expect(page.locator(".chips")).toHaveCount(0);
    await expect(page.locator(".msg-row .hov")).toBeVisible();
    // the model read the file's words
    await expect(page.locator(".reply .text")).toContainText("ABC123", {
      ignoreCase: true,
      timeout: 60_000,
    });
    await page.screenshot({ path: `${SCREENS}/attach-sent.png` });
  } finally {
    // the model is the real one: nothing to stop
  }
});

// FR-chat-7
test("drop_file_attaches", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "拖甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "拖甲");
    const drag = (type: string) =>
      page.evaluate((t) => {
        const dt = new DataTransfer();
        dt.items.add(
          new File(["拖進來的字"], "拖.txt", { type: "text/plain" }),
        );
        window.dispatchEvent(
          new DragEvent(t, {
            dataTransfer: dt,
            bubbles: true,
            cancelable: true,
          }),
        );
      }, type);
    await drag("dragenter");
    await expect(page.getByText("放開就加進這則訊息")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/attach-drop-cover.png` });
    await drag("drop");
    await expect(page.getByText("放開就加進這則訊息")).toHaveCount(0);
    await expect(page.locator(".chips .file-card")).toContainText("拖.txt");
  } finally {
    // the model is the real one: nothing to stop
  }
});

async function pastePicture(page: Page) {
  await box(page).evaluate((el, b64) => {
    const bin = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const dt = new DataTransfer();
    dt.items.add(new File([bin], "image.png", { type: "image/png" }));
    el.dispatchEvent(
      new ClipboardEvent("paste", {
        clipboardData: dt,
        bubbles: true,
        cancelable: true,
      }),
    );
  }, PNG);
}

test("paste_image_attaches @paid", async ({ page, context }) => {
  try {
    await login(context);
    await grokBot(context, "貼甲");
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "貼甲");
    await pastePicture(page);
    await expect(page.locator(".chips .file-thumb")).toBeVisible();
    await expect(page.locator(".chips .file-card")).toContainText("貼上的圖片");
    await box(page).fill("這張圖整片是什麼顏色？只回一個字");
    await box(page).press("Enter");
    await expect(page.locator(".msg-row.user .file-thumb")).toBeVisible();
    // Grok sees pictures: it answers, and no "asking again without the picture" note
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    await expect(page.locator(".reply .text")).toContainText("紅");
    await expect(page.locator(".msg-row .hov")).toBeVisible();
    await expect(page.locator(".reply .note")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/attach-image-sent.png` });
  } finally {
    // the model is the real one: nothing to stop
  }
});

test("too_big_shows_red_text", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "大甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "大甲");
    const big = path.resolve(import.meta.dirname, "../../target/e2e-big.bin");
    writeFileSync(big, Buffer.alloc(50 * 1024 * 1024 + 1));
    await page.getByTestId("file-input").setInputFiles(big);
    rmSync(big);
    const red = page.getByRole("alert");
    await expect(red).toHaveText("「e2e-big.bin」超過 50 MB");
    await expect(page.locator(".chips .file-card")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/attach-too-big.png` });
  } finally {
    // the model is the real one: nothing to stop
  }
});

test("model_without_vision_asked_again_without_picture", async ({
  page,
  context,
}) => {
  test.setTimeout(150_000);
  try {
    await login(context);
    await makeBot(context, "盲甲", ["husky"]);
    await openChat(page, "盲甲");
    await pastePicture(page);
    await expect(page.locator(".chips .file-thumb")).toBeVisible();
    // a plain answer is asked for: a real model given 「看圖」 alone may ask back what to look at
    await box(page).fill(
      "說一句話描述這張圖；看不到圖就只回「看不到圖」。不要問我問題，也不要用任何工具。",
    );
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await expect(page.locator(".mood")).toContainText("完成", {
      timeout: 60_000,
    });
    await seeHow(page);
    await expect(page.locator(".reply .note")).toContainText("不附圖再問一次");
    // remembered: the next picture is not even tried
    await pastePicture(page);
    await box(page).fill(
      "再一張：一樣只回一句話，看不到就只回「看不到圖」。不要問我問題，也不要用任何工具。",
    );
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toHaveCount(2, {
      timeout: 60_000,
    });
    // remembered: no second "asking again" note for the next picture
    await seeHow(page);
    await expect(page.locator(".reply .note")).toHaveCount(1);
  } finally {
    // the model is the real one: nothing to stop
  }
});

import { rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const box = (page: Page) => page.getByLabel("訊息");

const PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  await rail(page).getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
}

// FR-chat-7
test("paperclip_attaches_and_sends", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "附甲", [svc]);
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
    await box(page).fill("看這個");
    await page.screenshot({ path: `${SCREENS}/attach-chip.png` });
    await box(page).press("Enter");
    await expect(page.locator(".msg-row.user .file-card")).toContainText(
      "筆記.txt",
    );
    await expect(page.locator(".chips")).toHaveCount(0);
    await expect(page.locator(".msg-row .hov")).toBeVisible();
    // the model read the file's words
    expect(svc.asked.at(-1)).toContain("附件裡的字 ABC123");
    expect(svc.asked.at(-1)).toContain("筆記.txt");
    await page.screenshot({ path: `${SCREENS}/attach-sent.png` });
  } finally {
    await svc.stop();
  }
});

// FR-chat-7
test("drop_file_attaches", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "拖甲", [svc]);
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
    await svc.stop();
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

test("paste_image_attaches", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "貼甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "貼甲");
    await pastePicture(page);
    await expect(page.locator(".chips .file-thumb")).toBeVisible();
    await expect(page.locator(".chips .file-card")).toContainText("貼上的圖片");
    await box(page).fill("這是什麼");
    await box(page).press("Enter");
    await expect(page.locator(".msg-row.user .file-thumb")).toBeVisible();
    await expect(page.locator(".msg-row .hov")).toBeVisible();
    // the picture went to the model as a picture
    expect(svc.asked.at(-1)).toContain("image_url");
    expect(svc.asked.at(-1)).toContain("data:image/png;base64,");
    await page.screenshot({ path: `${SCREENS}/attach-image-sent.png` });
  } finally {
    await svc.stop();
  }
});

test("too_big_shows_red_text", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "大甲", [svc]);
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
    await svc.stop();
  }
});

test("model_without_vision_asked_again_without_picture", async ({
  page,
  context,
}) => {
  const svc = await fakeService({ noImages: true });
  try {
    await login(context);
    await makeBot(context, "盲甲", [svc]);
    await openChat(page, "盲甲");
    await pastePicture(page);
    await expect(page.locator(".chips .file-thumb")).toBeVisible();
    await box(page).fill("看圖");
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toContainText("你好");
    await expect(page.locator(".reply .note")).toContainText("不附圖再問一次");
    expect(svc.asked).toHaveLength(2);
    expect(svc.asked[0]).toContain("image_url");
    expect(svc.asked[1]).not.toContain("image_url");
    // remembered: the next picture is not even tried
    await pastePicture(page);
    await box(page).fill("再一張");
    await box(page).press("Enter");
    await expect(page.locator(".reply .text")).toHaveCount(2);
    expect(svc.asked).toHaveLength(3);
    expect(svc.asked[2]).not.toContain("image_url");
  } finally {
    await svc.stop();
  }
});

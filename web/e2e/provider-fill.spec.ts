import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { login, makeBot, realConfig, SCREENS, seeHow } from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 200_000 });

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });

/** An address nothing listens on, so a test of it fails. */
async function deadAddress() {
  const s = createServer();
  await new Promise<void>((r) => s.listen(0, "127.0.0.1", r));
  const { port } = s.address() as AddressInfo;
  await new Promise<void>((r) => s.close(() => r()));
  return `http://127.0.0.1:${port}/v1`;
}

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

test("rail_face_follows_the_bots_state", async ({ page, context }) => {
  try {
    await login(context);
    await makeBot(context, "臉甲", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/");
    await rail(page).getByRole("link", { name: "臉甲" }).click();
    const face = rail(page).locator('a[aria-label="臉甲"] svg');
    await expect(face).not.toHaveAttribute("data-state", /./);
    await say(page, "請用繁體中文寫一篇大約五百字的文章，介紹台北的歷史。");
    await expect(face).toHaveAttribute("data-state", /think|type/);
    await page.screenshot({ path: `${SCREENS}/rail-face-answering.png` });
    // husky is shared and sometimes thinks long under suite load; a shorter piece still shows think/type first
    await expect(face).toHaveAttribute("data-state", "done", {
      timeout: 150_000,
    });
    await expect(face).not.toHaveAttribute("data-state", /./);
  } finally {
    // the model is the real husky: nothing to stop
  }
});

// FR-prov-4, FR-prov-6, NFR-prov-8
test("typed_model_and_destination_sentence", async ({ page, context }) => {
  const dead = await deadAddress();
  try {
    await login(context);
    await page.setViewportSize({ width: 1440, height: 900 });
    const made = await context.request.post("/api/providers", {
      data: { name: "沒有清單", protocol: "openai", base_url: dead },
    });
    expect(made.ok()).toBeTruthy();
    await makeBot(context, "手打甲", ["husky"]);

    // the service panel: where the conversation goes, the typed model, the key
    await page.goto("/#/manage/models");
    await page.locator(".ui-list-text", { hasText: "沒有清單" }).click();
    await expect(page.locator(".sends-to")).toHaveText(
      /對話會送到 127\.0\.0\.1:\d+（本機）/,
    );
    await page.getByLabel("模型", { exact: true }).fill("my-own");
    await page.getByLabel("問題").fill("嗨");
    await page.getByRole("button", { name: "試問一句" }).click();
    await expect(page.locator(".msg.bad")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/service-panel-typed-model.png` });

    // the Bot page: pick "手動輸入…", type a name for the service without a list
    await page.goto("/#/manage/bots");
    await page.getByRole("link", { name: /手打甲/ }).click();
    await expect(page.locator(".sends-to").first()).toContainText("對話會送到");
    await page.getByRole("button", { name: "主要模型" }).click();
    await page.getByRole("option", { name: "手動輸入…" }).click();
    await page.getByLabel("服務").selectOption({ label: "沒有清單" });
    await page.getByLabel("模型名稱").fill("my-own");
    await page.screenshot({ path: `${SCREENS}/bot-model-typed-open.png` });
    await page.getByRole("button", { name: "用這個" }).click();
    await expect(page.getByRole("button", { name: "主要模型" })).toContainText(
      "my-own",
    );
    await expect(page.locator(".sends-to").first()).toContainText("（本機）");
    await page.screenshot({ path: `${SCREENS}/bot-model-typed-saved.png` });
  } finally {
    // the model is the real husky: nothing to stop
  }
});

// FR-prov-9
test("changed_model_leaves_a_note", async ({ page, context }) => {
  const husky = realConfig("husky");
  try {
    await login(context);
    await page.setViewportSize({ width: 1440, height: 900 });
    const id = await makeBot(context, "換模型甲", ["husky"]);
    const other = await context.request.post("/api/providers", {
      data: {
        name: "第二家",
        protocol: "openai",
        base_url: husky.url,
        key: husky.key,
      },
    });
    const p2 = ((await other.json()) as { id: number }).id;
    await page.goto("/#/");
    await rail(page).getByRole("link", { name: "換模型甲" }).click();
    await say(page, "第一句，請用一句話回");
    await expect(page.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });
    await expect(
      page.getByRole("button", { name: "停止", exact: true }),
    ).toHaveCount(0, {
      timeout: 60_000,
    });
    await expect(page.locator(".reply .note")).toHaveCount(0);
    const put = await context.request.put(`/api/bots/${id}/models`, {
      data: {
        main: { provider_id: p2, model: "husky", thinking: "auto" },
        fallbacks: [],
      },
    });
    expect(put.ok()).toBeTruthy();
    await say(page, "第二句，請用一句話回");
    await expect(page.locator(".reply .text")).toHaveCount(2, {
      timeout: 60_000,
    });
    await seeHow(page);
    await expect(page.locator(".reply").last()).toContainText(
      "改用 husky・第二家 回答（上一個是 husky・換模型甲服務0）",
    );
    await page.screenshot({ path: `${SCREENS}/model-changed-note.png` });
  } finally {
    // the model is the real husky: nothing to stop
  }
});

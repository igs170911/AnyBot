import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

const chunk = (delta: object, extra: object = {}) =>
  `data: ${JSON.stringify({ choices: [{ delta, finish_reason: null }], ...extra })}\n\n`;

/** A fake OpenAI-compatible service: two models, and a slow two-part answer. */
async function fakeService() {
  const server = createServer((req, res) => {
    if (req.url === "/v1/models") {
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ data: [{ id: "tiny" }, { id: "small" }] }));
      return;
    }
    res.setHeader("Content-Type", "text/event-stream");
    res.write(chunk({ content: "你好，" }));
    setTimeout(() => {
      res.write(chunk({ content: "這是回答" }));
      res.write(
        `data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 3, completion_tokens: 4 } })}\n\n`,
      );
      res.end("data: [DONE]\n\n");
    }, 1500);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/v1`,
    stop: () => new Promise<void>((r) => server.close(() => r())),
  };
}

test("try_streams_answer", async ({ page, context }) => {
  const fake = await fakeService();
  try {
    await login(context);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto("/#/manage/models");
    await page.getByRole("button", { name: "加服務" }).click();
    await page.getByLabel("名稱").fill("測試服務");
    await page.getByLabel("網址").fill(fake.url);
    await page.getByRole("button", { name: "測試連線" }).click();
    await expect(page.getByText("連上了，找到 2 個模型")).toBeVisible();
    await page.getByRole("button", { name: "加入", exact: true }).click();

    const row = page.getByRole("button", { name: /測試服務/ });
    await expect(row).toContainText("本機");
    await expect(row).toContainText("2 個模型");
    await page.screenshot({ path: `${SCREENS}/models.png` });

    await row.click();
    await page.getByLabel("問題").fill("嗨");
    await page.getByRole("button", { name: "試問一句" }).click();
    const answer = page.locator(".answer");
    // The first part is on screen while the rest is still on its way.
    await expect(answer).toHaveText("你好，");
    await expect(answer).toHaveText("你好，這是回答");
  } finally {
    await fake.stop();
  }
});

import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

const chunk = (content: string) =>
  `data: ${JSON.stringify({ choices: [{ delta: { content }, finish_reason: null }] })}\n\n`;
const usage = `data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 3, completion_tokens: 4 } })}\n\n`;

/**
 * A fake OpenAI-compatible service. A question containing 慢 gets one piece,
 * then a pause of `pause` ms, then the rest; any other question gets a
 * two-piece answer. With `fail` it always answers 401.
 */
async function fakeService(opts: { pause?: number; fail?: boolean } = {}) {
  const asked: string[] = [];
  const server = createServer((req, res) => {
    if (req.url === "/v1/models") {
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ data: [{ id: "m" }] }));
      return;
    }
    let raw = "";
    req.on("data", (d: Buffer) => {
      raw += d.toString();
    });
    req.on("end", () => {
      if (opts.fail) {
        res.statusCode = 401;
        res.setHeader("Content-Type", "application/json");
        res.end(JSON.stringify({ error: { code: "invalid_api_key" } }));
        return;
      }
      const body = JSON.parse(raw) as {
        messages: { role: string; content: unknown }[];
      };
      const last = body.messages.filter((m) => m.role === "user").at(-1);
      const text = JSON.stringify(last?.content ?? "");
      asked.push(text);
      res.setHeader("Content-Type", "text/event-stream");
      const slow = text.includes("慢");
      res.write(chunk(slow ? "第一段" : "你好，"));
      const timer = setTimeout(
        () => {
          res.write(chunk(slow ? "收尾" : "這是回答"));
          res.write(usage);
          res.end("data: [DONE]\n\n");
        },
        slow ? (opts.pause ?? 1500) : 600,
      );
      res.on("close", () => clearTimeout(timer));
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/v1`,
    asked,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

type Fake = Awaited<ReturnType<typeof fakeService>>;

/** A Bot whose main model (and fallbacks) live on the given fake services. */
async function makeBot(context: BrowserContext, name: string, svcs: Fake[]) {
  const ids: number[] = [];
  for (const [i, s] of svcs.entries()) {
    const r = await context.request.post("/api/providers", {
      data: { name: `${name}服務${i}`, protocol: "openai", base_url: s.url },
    });
    ids.push(((await r.json()) as { id: number }).id);
  }
  const b = await context.request.post("/api/bots", { data: { name } });
  const bot = (await b.json()) as { id: number };
  const ref = (provider_id: number) => ({
    provider_id,
    model: "m",
    thinking: "auto",
  });
  const m = await context.request.put(`/api/bots/${bot.id}/models`, {
    data: { main: ref(ids[0] ?? 0), fallbacks: ids.slice(1).map(ref) },
  });
  expect(m.ok()).toBeTruthy();
  return bot.id;
}

async function openChat(page: Page, name: string) {
  await page.goto("/#/");
  const rail = page.getByRole("navigation", { name: "側邊欄" });
  await rail.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/#\/chat\/\d+$/);
}

async function say(page: Page, text: string) {
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

const reply = (page: Page) => page.locator(".reply .text");

test("send_and_stream", async ({ page, context }) => {
  const svc = await fakeService();
  try {
    await login(context);
    await makeBot(context, "聊天甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openChat(page, "聊天甲");
    await expect(page.getByLabel("訊息")).toHaveAttribute(
      "placeholder",
      "傳訊息給 聊天甲",
    );
    await say(page, "嗨");
    await expect(page.locator(".bubble")).toHaveText("嗨");
    // the first piece is on screen while the rest is still on its way
    await expect(reply(page)).toHaveText("你好，");
    await expect(reply(page)).toHaveText("你好，這是回答");
    await expect(page.locator(".reply .meta")).toContainText("m ·");
    await expect(page.locator(".reply .meta")).toContainText("7 token");
    await expect(page.locator(".mood")).toContainText("完成");

    await say(page, "再說一次");
    await expect(page.locator(".reply .text")).toHaveCount(2);
    await expect(page.locator(".reply .meta")).toHaveCount(2);
    await page.screenshot({ path: `${SCREENS}/chat.png` });

    // a phone-sized reload reads the history back
    await page.setViewportSize({ width: 390, height: 844 });
    await page.reload();
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(page.locator(".reply .text").first()).toHaveText(
      "你好，這是回答",
    );
    await page.screenshot({ path: `${SCREENS}/chat-mobile.png` });
  } finally {
    await svc.stop();
  }
});

test("stop_midway", async ({ page, context }) => {
  const svc = await fakeService({ pause: 20_000 });
  try {
    await login(context);
    await makeBot(context, "聊天乙", [svc]);
    await openChat(page, "聊天乙");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await expect(page.locator(".mood")).toContainText("回答中");
    await page.getByRole("button", { name: "停止" }).click();
    await expect(page.locator(".reply .meta")).toContainText("已停止");
    await expect(reply(page)).toHaveText("第一段");
    await expect(page.getByRole("button", { name: "停止" })).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("queued_interject_runs_next", async ({ page, context }) => {
  const svc = await fakeService({ pause: 1500 });
  try {
    await login(context);
    await makeBot(context, "聊天丙", [svc]);
    await openChat(page, "聊天丙");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    await say(page, "第二句");
    await expect(page.locator(".queued")).toContainText("已排入「第二句」");
    // the queued message becomes a bubble and gets its own answer
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(page.locator(".queued")).toHaveCount(0);
    await expect(reply(page).first()).toHaveText("第一段收尾");
    await expect(reply(page).nth(1)).toHaveText("你好，這是回答");
    expect(svc.asked.at(-1)).toContain("第二句");
  } finally {
    await svc.stop();
  }
});

test("immediate_interject_restarts", async ({ page, context }) => {
  const svc = await fakeService({ pause: 20_000 });
  try {
    await login(context);
    await makeBot(context, "聊天丁", [svc]);
    await openChat(page, "聊天丁");
    await say(page, "慢慢說");
    await expect(reply(page)).toHaveText("第一段");
    const box = page.getByLabel("訊息");
    await box.fill("改問這個");
    await box.press("Control+Enter");
    await expect(page.locator(".bubble")).toHaveCount(2);
    await expect(reply(page).nth(1)).toHaveText("你好，這是回答");
    await expect(reply(page).first()).toHaveText("第一段");
    await expect(page.locator(".reply .meta").first()).toContainText("已停止");
    await expect(page.locator(".queued")).toHaveCount(0);
  } finally {
    await svc.stop();
  }
});

test("fallback_to_second_service", async ({ page, context }) => {
  const bad = await fakeService({ fail: true });
  const good = await fakeService();
  try {
    await login(context);
    await makeBot(context, "聊天戊", [bad, good]);
    await openChat(page, "聊天戊");
    await say(page, "嗨");
    await expect(page.locator(".reply .note")).toContainText("金鑰不能用");
    await expect(reply(page)).toHaveText("你好，這是回答");
    expect(good.asked).toHaveLength(1);
  } finally {
    await bad.stop();
    await good.stop();
  }
});

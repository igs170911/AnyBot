import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-credit-data");

/** An OpenRouter service shows its remaining credit in the usage section. */
test("openrouter_credit_shows_in_the_usage_section", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  // a pretend OpenRouter: credits need a management key, the key call answers
  const seen: string[] = [];
  const fake = createServer((req, res) => {
    seen.push(`${req.url} ${req.headers.authorization ?? ""}`);
    res.setHeader("Content-Type", "application/json");
    if (req.url === "/openrouter/v1/key") {
      res.end(
        JSON.stringify({
          data: { limit: 40, limit_remaining: 12.5, usage: 27.5 },
        }),
      );
    } else if (req.url === "/openrouter/v1/models") {
      res.end(JSON.stringify({ data: [{ id: "m" }] }));
    } else {
      res.statusCode = 403;
      res.end("{}");
    }
  });
  await new Promise<void>((ok) => fake.listen(0, "127.0.0.1", ok));
  const addr = fake.address();
  const port = typeof addr === "object" && addr ? addr.port : 0;
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(context);
    const made = await context.request.post("/api/providers", {
      data: {
        name: "OpenRouter",
        protocol: "openai",
        base_url: `http://127.0.0.1:${port}/openrouter/v1`,
        key: "sk-or-e2e",
      },
    });
    expect(made.ok()).toBeTruthy();
    const page = await context.newPage();
    await page.goto("/#/manage/models");
    await page.getByRole("button", { name: /OpenRouter/ }).click();
    const usage = page.getByRole("region", { name: "用量" });
    await expect(usage).toContainText("餘額");
    await expect(usage).toContainText("已用 69% · 剩 31%");
    await expect(usage).toContainText("剩 $12.50");
    await page.screenshot({ path: `${SCREENS}/usage-credit.png` });
    expect(seen.some((s) => s.includes("Bearer sk-or-e2e"))).toBeTruthy();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({ path: `${SCREENS}/usage-credit-mobile.png` });
  } finally {
    await context.close();
    fake.close();
    await server.stop();
  }
});

import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import { freshDir, joinHand, startServer } from "./machineHelpers";

/**
 * Commands on a hand (#125): they start in the hand's own sandbox, closed to
 * what the host's block rules say, and a command the rules allow is no longer
 * asked about just because it runs on another computer.
 */
const WORK = path.resolve(import.meta.dirname, "../../target/e2e-work");

// FR-files-6, FR-gate-19
test("a_command_on_a_hand_runs_by_the_rules_and_is_kept_in_the_hands_sandbox", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const server = await startServer(freshDir("e2e-hand-shell-host"));
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  const hand = await joinHand(ctx, server.url, freshDir("e2e-hand-shell-hand"));
  const dir = path.join(WORK, `hand-shell-${Date.now()}`);
  const secret = path.join(dir, "secret");
  const work = path.join(dir, "work");
  mkdirSync(secret, { recursive: true });
  mkdirSync(work, { recursive: true });
  writeFileSync(path.join(secret, "token.txt"), "HAND-TOP-SECRET");
  try {
    const list = (await (await ctx.request.get("/api/machines")).json()) as {
      machines: {
        id: number;
        is_host: boolean;
        caps?: { sandbox?: boolean };
      }[];
    };
    const machine = String(list.machines.find((m) => !m.is_host)?.id);
    const svc = await loopService((s): Move => {
      if (s.results === 0)
        return {
          call: [
            { name: "shell", args: { command: "echo on-the-hand", machine } },
          ],
        };
      if (s.results === 1)
        return {
          call: [
            {
              name: "shell",
              args: {
                command: `f=${secret}/token.txt; cat "$f"; echo after`,
                machine,
              },
            },
          ],
        };
      return { say: "兩個指令都跑完了。" };
    });
    const bot = await loopBot(ctx, "手腳指令", svc, {
      "bot.tools.files": true,
      "bot.permission_mode": "rules",
    });
    const rule = await ctx.request.post(`/api/gate/rules?bot=${bot}`, {
      data: {
        category: "file",
        action: "*",
        target: `${secret}/**`,
        result: "block",
      },
    });
    expect(rule.ok()).toBeTruthy();
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("在手腳上跑指令");
    await page.getByLabel("訊息").press("Enter");
    const card = page.getByRole("region", { name: "權限核准" });
    // the second command hides its path in a variable: the gate cannot see it, so it asks
    let cards = 0;
    const reply = page.locator(".reply .text").last();
    for (
      let i = 0;
      i < 40 && !(await reply.filter({ hasText: "跑完了" }).count());
      i += 1
    ) {
      const once = card.getByRole("button", { name: "這次允許" });
      if (await once.count()) {
        cards += 1;
        await once.click().catch(() => undefined);
      }
      await page.waitForTimeout(400);
    }
    await expect(reply).toContainText("跑完了");
    // only the second one asked: the first went by the rules, in the hand's sandbox
    expect(cards).toBe(1);
    expect(svc.seen[1]?.toolOut).toContain("on-the-hand");
    const out = svc.seen[2]?.toolOut ?? "";
    expect(out).toContain("Permission denied");
    expect(out).not.toContain("HAND-TOP-SECRET");
    expect(out).toContain("after");
    await svc.stop();
  } finally {
    await hand.kill();
    await ctx.close();
    await server.stop();
  }
});

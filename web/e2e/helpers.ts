import { spawn } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import os from "node:os";
import path from "node:path";
import {
  type BrowserContext,
  expect,
  type Locator,
  type Page,
  test,
} from "@playwright/test";

/** Whether a request to a fake model is a side one (title, summary, quick question, memory
 * tidying), told by its output cap: those set a small one (8,192 at most, crates/agent/src/ask.rs), while since #686 the turn
 * itself carries the model's whole cap (32,000), so the cap merely being there says nothing.
 * Both fake models use this, so neither can go back to "a cap means a title". */
export function isAside(maxTokens: number | undefined): boolean {
  return maxTokens !== undefined && maxTokens <= 8192;
}

/** The newest answer as it reads now: while it is still coming, a short one is in `.reply-live`
 * (58ecf6a8: what a Bot says on the way is not shown as the answer yet); once done, in
 * `.reply .text`. */
export function answerNow(page: Page) {
  return answers(page).last();
}

/** Every answer in the chat, each as it reads now (see [`answerNow`]). */
export function answers(page: Page) {
  return page.locator(".reply .reply-live, .reply .text");
}

export const PASSWORD = "e2e-password-123";
export const SCREENS = path.resolve(
  import.meta.dirname,
  "../../target/screens",
);

/** Log in through the API; the context keeps the session cookie. */
export async function login(
  context: BrowserContext,
  opts: { bot?: boolean } = {},
) {
  const state = await context.request.get("/api/auth/state");
  const { password_set } = (await state.json()) as { password_set: boolean };
  const path = password_set ? "/api/auth/login" : "/api/auth/setup";
  const res = await context.request.post(path, {
    data: { password: PASSWORD },
  });
  if (!res.ok()) throw new Error(`login failed: ${res.status()}`);
  await pastSetup(context, opts.bot ?? true);
}

/**
 * A fresh data dir shows the three first-run steps until it has a service
 * and a Bot. Specs that are not about those steps start past them: the
 * missing pieces are added through the API (the address is never called);
 * `bot: false` leaves out the Bot for specs that count their own.
 */
async function pastSetup(context: BrowserContext, withBot: boolean) {
  const step = async () =>
    (
      (await (await context.request.get("/api/setup")).json()) as {
        step: number | null;
      }
    ).step;
  if ((await step()) === 2) {
    const r = await context.request.post("/api/providers", {
      data: {
        name: "起步服務",
        protocol: "openai",
        base_url: "http://127.0.0.1:9/v1",
      },
    });
    if (!r.ok()) throw new Error(`seed service failed: ${r.status()}`);
  }
  if (withBot && (await step()) === 3) {
    const r = await context.request.post("/api/bots", {
      data: { name: "起步 Bot" },
    });
    if (!r.ok()) throw new Error(`seed bot failed: ${r.status()}`);
  }
}

export async function openDiagnostics(page: Page) {
  // 診斷 sits in the folded 「連線、更新、診斷」, which this address opens
  await page.goto("/#/manage/system/more");
  await expect(page.getByRole("heading", { name: "診斷" })).toBeVisible();
}

export type TestServer = { url: string; stop: () => Promise<void> };

/** Start the binary on a throwaway data dir; stops by PID. */
export async function startServer(dataDir: string): Promise<TestServer> {
  const bin = path.resolve(import.meta.dirname, "../../target/debug/anybot");
  mkdirSync(dataDir, { recursive: true });
  const child = spawn(bin, ["--data", dataDir], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  const url = await new Promise<string>((resolve, reject) => {
    let out = "";
    child.once("exit", () => reject(new Error("server exited")));
    child.stdout.on("data", (d: Buffer) => {
      out += d.toString();
      const m = out.match(/url (http:\/\/\S+)/);
      if (m?.[1]) resolve(m[1].replace("0.0.0.0", "127.0.0.1"));
    });
  });
  child.removeAllListeners("exit");
  const stop = () =>
    new Promise<void>((resolve) => {
      child.once("exit", () => resolve());
      child.kill("SIGTERM");
    });
  return { url, stop };
}

const chunk = (content: string) =>
  `data: ${JSON.stringify({ choices: [{ delta: { content }, finish_reason: null }] })}\n\n`;
const usage = `data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 3, completion_tokens: 4 } })}\n\n`;

/**
 * A fake OpenAI-compatible service. A question containing 慢 gets one piece,
 * then a pause of `pause` ms, then the rest; any other question gets a
 * two-piece answer. A question containing 排版 gets `rich` (Markdown) in two
 * pieces. With `fail` it always answers 401. With `say` every other question
 * gets exactly that text (a group member can then name another with @), after
 * `delay` ms. `models` lists the model name of each request, in order.
 */
export async function fakeService(
  opts: {
    pause?: number;
    /** Slow answers wait for `release()` instead of `pause`. */
    hold?: boolean;
    fail?: boolean;
    rich?: string;
    say?: string;
    delay?: number;
    /** The k-th answered question gets the k-th text (the last one repeats). */
    sequence?: string[];
    /** The first this many requests answer 401. */
    failFirst?: number;
    /** The first this many answer requests (not title requests) fail. */
    failAnswers?: number;
    /** What a failing request answers (default 401 invalid_api_key): 429 is a temporary failure. */
    failWith?: { status: number; code?: string };
    /** What the memory tidying (a request with max_tokens that is not a title) answers. */
    tidy?: string;
    /** Answer 400 to any request that carries a picture. */
    noImages?: boolean;
  } = {},
) {
  const asked: string[] = [];
  const held: (() => void)[] = [];
  let failed = 0;
  let failedAnswers = 0;
  const models: string[] = [];
  const server = createServer((req, res) => {
    if (req.url === "/v1/models") {
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ data: [{ id: "m" }] }));
      return;
    }
    // the server asks what is left on the account now and then, at any time: this service does not say
    if (req.method !== "POST") {
      res.statusCode = 404;
      res.end();
      return;
    }
    let raw = "";
    req.on("data", (d: Buffer) => {
      raw += d.toString();
    });
    req.on("end", () => {
      const body = JSON.parse(raw) as {
        model?: string;
        max_tokens?: number;
        messages: { role: string; content: unknown }[];
      };
      const aside = isAside(body.max_tokens);
      const answer = !aside;
      if (
        opts.fail ||
        (opts.failFirst ?? 0) > failed++ ||
        (answer && (opts.failAnswers ?? 0) > failedAnswers++)
      ) {
        const how = opts.failWith ?? { status: 401, code: "invalid_api_key" };
        res.statusCode = how.status;
        // a rate limit is retried by the client; no waiting in tests
        if (how.status === 429) res.setHeader("Retry-After", "0");
        res.setHeader("Content-Type", "application/json");
        res.end(JSON.stringify({ error: { code: how.code } }));
        return;
      }
      if (
        aside &&
        opts.tidy !== undefined &&
        JSON.stringify(body.messages).includes("整理一個 Bot 的長期記憶")
      ) {
        // the memory tidying asks one question after a conversation
        res.setHeader("Content-Type", "text/event-stream");
        res.write(chunk(opts.tidy));
        res.end("data: [DONE]\n\n");
        return;
      }
      if (aside) {
        // a request for a thread title: answer at once, do not count it
        res.setHeader("Content-Type", "text/event-stream");
        res.write(chunk("測試標題"));
        res.end("data: [DONE]\n\n");
        return;
      }
      const last = body.messages.filter((m) => m.role === "user").at(-1);
      const text = JSON.stringify(last?.content ?? "");
      asked.push(text);
      models.push(body.model ?? "");
      if (
        opts.noImages &&
        JSON.stringify(body.messages).includes("image_url")
      ) {
        res.statusCode = 400;
        res.setHeader("Content-Type", "application/json");
        res.end(
          JSON.stringify({
            error: { message: "image input is not supported" },
          }),
        );
        return;
      }
      res.setHeader("Content-Type", "text/event-stream");
      const say =
        opts.sequence?.[Math.min(asked.length, opts.sequence.length) - 1] ??
        opts.say;
      if (say !== undefined && !text.includes("慢")) {
        const timer = setTimeout(() => {
          res.write(chunk(say));
          res.write(usage);
          res.end("data: [DONE]\n\n");
        }, opts.delay ?? 300);
        res.on("close", () => clearTimeout(timer));
        return;
      }
      if (opts.rich && text.includes("排版")) {
        const half = Math.floor(opts.rich.length / 2);
        res.write(chunk(opts.rich.slice(0, half)));
        res.write(chunk(opts.rich.slice(half)));
        res.write(usage);
        res.end("data: [DONE]\n\n");
        return;
      }
      const slow = text.includes("慢");
      res.write(chunk(slow ? "第一段" : "你好，"));
      const finish = () => {
        res.write(chunk(slow ? "收尾" : "這是回答"));
        res.write(usage);
        res.end("data: [DONE]\n\n");
      };
      if (slow && opts.hold) {
        held.push(finish);
        return;
      }
      const timer = setTimeout(finish, slow ? (opts.pause ?? 1500) : 600);
      res.on("close", () => clearTimeout(timer));
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/v1`,
    asked,
    models,
    /** Let every held slow answer finish. */
    release: () => {
      for (const f of held.splice(0)) f();
    },
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

export type Fake = Awaited<ReturnType<typeof fakeService>>;

/**
 * The real test model (husky, an OpenAI-compatible vLLM). Fails loudly when its files are missing; only the
 * checks on GitHub, which cannot reach it, say so (E2E_NO_MODEL), and the test is listed as skipped there.
 */
export function realConfig(which: "husky" | "xai") {
  test.skip(process.env.E2E_NO_MODEL === "1", `needs the model ${which}`);
  const dir = path.join(os.homedir(), ".config/anybot-dev");
  const read = (f: string) => {
    try {
      return readFileSync(path.join(dir, f), "utf8").trim();
    } catch {
      throw new Error(
        `the real model (${which}) is required for this e2e: ${dir}/${f} is missing`,
      );
    }
  };
  return { url: read(`${which}.url`), key: read(`${which}.key`) };
}

/** Where a Bot's model lives: a fake service, or the real husky. */
export type Backend = Fake | "husky" | "grok";

/**
 * A Bot whose main model (and fallbacks) live on the given services; `"husky"`
 * is the real model (model name `husky`), anything else a fake service.
 */
export async function makeBot(
  context: BrowserContext,
  name: string,
  svcs: Backend[],
  model = "m",
) {
  const ids: number[] = [];
  for (const [i, s] of svcs.entries()) {
    const h =
      s === "husky"
        ? realConfig("husky")
        : s === "grok"
          ? realConfig("xai")
          : undefined;
    const r = await context.request.post("/api/providers", {
      data: {
        name: `${name}服務${i}`,
        protocol: "openai",
        base_url: h ? h.url : (s as Fake).url,
        ...(h ? { key: h.key } : {}),
      },
    });
    ids.push(((await r.json()) as { id: number }).id);
  }
  const b = await context.request.post("/api/bots", { data: { name } });
  const bot = (await b.json()) as { id: number };
  const ref = (provider_id: number, i: number) => ({
    provider_id,
    model:
      svcs[i] === "husky"
        ? "husky"
        : svcs[i] === "grok"
          ? "grok-4.20-0309-non-reasoning"
          : model,
    thinking: "auto",
  });
  const m = await context.request.put(`/api/bots/${bot.id}/models`, {
    data: {
      main: ref(ids[0] ?? 0, 0),
      fallbacks: ids.slice(1).map((id, i) => ref(id, i + 1)),
    },
  });
  expect(m.ok()).toBeTruthy();
  return bot.id;
}

/** A Bot on the real husky model. Returns the Bot id. */
export const realBot = (context: BrowserContext, name: string) =>
  makeBot(context, name, ["husky"]);

/**
 * The chat's 停止 button. The name is matched exactly: a plain name match is a
 * substring match, and Bots other specs left behind (「停止甲」) have
 * 「停止甲 選項」 buttons in the rail.
 */
export const stopButton = (page: Page) =>
  page.getByRole("button", { name: "停止", exact: true });

/** The conversation switcher the chat header's title opens (popover, or sheet on a phone). */
export const switcher = (page: Page) =>
  page.getByRole("dialog", { name: "切換對話" });

/** Open a tab of a settings page (管理 › Bot, 管理 › 安全). */
export async function settingsTab(page: Page, name: string) {
  await page
    .getByRole("group", { name: /^(設定|安全)分頁$/ })
    .getByText(name, { exact: true })
    .click();
}

/** The phone's Bot list, gone to by hand: opened first, AnyBot shows 「現在」 while something waits. */
export async function phoneHome(page: Page) {
  await page.goto("/#/now");
  await expect(page.getByRole("heading", { name: "現在" })).toBeVisible();
  await page.goto("/#/");
}

/** Open the title switcher if it is not open yet. */
export async function openSwitcher(page: Page) {
  if ((await switcher(page).count()) === 0)
    await page.locator(".top .ts-btn").click();
  await expect(switcher(page)).toBeVisible();
  return switcher(page);
}

/** Pick an option of a Select (the button named `label`, then the option by its text). */
export async function pick(
  scope: Pick<Page, "getByRole">,
  label: string | RegExp,
  option: string,
) {
  await scope.getByRole("button", { name: label, exact: true }).click();
  await scope.getByRole("option", { name: option, exact: true }).click();
}

/** A Bot on Grok (xAI), the real model that sees pictures. Keep its calls few. */
export const grokBot = (context: BrowserContext, name: string) =>
  makeBot(context, name, ["grok"]);

/** Opens 「看過程」 of every answer: notes, steps and the original text are folded in there. */
export async function seeHow(page: Page) {
  const folds = page.getByRole("button", { name: "看過程", exact: true });
  for (const b of await folds.all())
    if ((await b.getAttribute("aria-expanded")) !== "true") await b.click();
}

/** Opens 「看過程」 until `what`, which arrives after its answer and folds into it, is there. */
export async function seeHowUntil(page: Page, what: Locator) {
  await expect(async () => {
    await seeHow(page);
    await expect(what).toBeVisible({ timeout: 1_000 });
  }).toPass({ timeout: 15_000 });
}

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import type { BrowserContext } from "@playwright/test";
import { expect } from "@playwright/test";

/** What the fake model sees of one request. */
export type Seen = {
  /** Text of every message by role, joined. */
  user: string;
  system: string;
  /** How many tool results the conversation holds. */
  results: number;
  /** What the tool results say. */
  toolOut: string;
  /** Names of the tools offered. */
  tools: string[];
  /** The request is a summary or a thread title, not a step. */
  aside: boolean;
  /** The request asks the model to think about being stuck. */
  stuck: boolean;
};

/** What the fake model does with a request. */
export type Move =
  | { say: string; delay?: number }
  | { call: { name: string; args: unknown }[]; say?: string };

type Body = {
  max_tokens?: number;
  tools?: { function: { name: string } }[];
  messages: { role: string; content: unknown; tool_calls?: unknown }[];
};

const piece = (delta: unknown, finish: string | null = null) =>
  `data: ${JSON.stringify({ choices: [{ delta, finish_reason: finish }] })}\n\n`;

function look(b: Body): Seen {
  const text = (role: string) =>
    b.messages
      .filter((m) => m.role === role)
      .map((m) => JSON.stringify(m.content))
      .join("\n");
  const system = text("system");
  const last = JSON.stringify(b.messages.at(-1)?.content ?? "");
  return {
    user: text("user"),
    system,
    results: b.messages.filter((m) => m.role === "tool").length,
    toolOut: text("tool"),
    tools: (b.tools ?? []).map((t) => t.function.name),
    // a title, summary or quick question sets a small cap (≤ 3,000); since #686 the main turn carries the
    // model's whole output cap (32,000) too, so the cap being there says nothing
    aside: b.max_tokens !== undefined && b.max_tokens <= 8000,
    stuck: last.includes("你卡住了"),
  };
}

/**
 * A fake OpenAI-compatible service whose answers come from `decide`, which
 * sees each request and says what to do. Titles and summaries are answered
 * by the service itself (`summary` is what a summary says).
 */
export async function loopService(
  decide: (seen: Seen, n: number) => Move,
  opts: {
    summary?: string;
    /** What looking back at a finished job (M4-29) answers. */
    learn?: string;
  } = {},
) {
  const seen: Seen[] = [];
  let n = 0;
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
      const body = JSON.parse(raw) as Body;
      const s = look(body);
      res.setHeader("Content-Type", "text/event-stream");
      if (s.aside) {
        const text = s.system.includes("【摘要】")
          ? (opts.summary ?? "目標：整理\n已經做完的：很多")
          : opts.learn !== undefined && s.system.includes("整理經驗")
            ? opts.learn
            : "標題";
        res.write(piece({ content: text }));
        res.end("data: [DONE]\n\n");
        return;
      }
      seen.push(s);
      const move = decide(s, n++);
      const send = () => {
        if ("call" in move) {
          if (move.say) res.write(piece({ content: move.say }));
          move.call.forEach((c, i) => {
            res.write(
              piece({
                tool_calls: [
                  {
                    index: i,
                    id: `call${n}_${i}`,
                    function: {
                      name: c.name,
                      arguments: JSON.stringify(c.args),
                    },
                  },
                ],
              }),
            );
          });
          res.write(piece({}, "tool_calls"));
        } else {
          res.write(piece({ content: move.say }));
          res.write(
            `data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 50, completion_tokens: 8 } })}\n\n`,
          );
        }
        res.end("data: [DONE]\n\n");
      };
      const timer = setTimeout(
        send,
        "delay" in move ? (move.delay ?? 100) : 100,
      );
      res.on("close", () => clearTimeout(timer));
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/v1`,
    seen,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

export type LoopSvc = Awaited<ReturnType<typeof loopService>>;

/** A Bot on a loop service, with some of its settings set. */
export async function loopBot(
  context: BrowserContext,
  name: string,
  svc: LoopSvc,
  settings: Record<string, unknown> = {},
) {
  const p = await context.request.post("/api/providers", {
    data: { name: `${name}服務`, protocol: "openai", base_url: svc.url },
  });
  const pid = ((await p.json()) as { id: number }).id;
  const b = await context.request.post("/api/bots", { data: { name } });
  const bot = ((await b.json()) as { id: number }).id;
  const m = await context.request.put(`/api/bots/${bot}/models`, {
    data: {
      main: { provider_id: pid, model: "m", thinking: "auto" },
      fallbacks: [],
    },
  });
  expect(m.ok()).toBeTruthy();
  for (const [key, value] of Object.entries(settings)) {
    const r = await context.request.put(`/api/settings/${key}?bot=${bot}`, {
      data: { value },
    });
    expect(r.ok(), `${key}: ${r.status()}`).toBeTruthy();
  }
  return bot;
}

/** Start the binary on a data dir; `kill` ends it at once, as a crash would. */
export async function startCrashable(dataDir: string) {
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
  const kill = () =>
    new Promise<void>((resolve) => {
      child.once("exit", () => resolve());
      child.kill("SIGKILL");
    });
  return { url, kill };
}

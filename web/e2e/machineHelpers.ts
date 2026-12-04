import { type ChildProcess, spawn } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import type { BrowserContext } from "@playwright/test";
import { startServer, type TestServer } from "./helpers";

const ROOT = path.resolve(import.meta.dirname, "../..");
const BIN = path.join(ROOT, "target/debug/anybot");

/** A throwaway data folder with a master key (the run never touches the real keyring). */
export function freshDir(name: string): string {
  const dir = path.join(ROOT, "target", name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}/master.key`, "ef".repeat(32), { mode: 0o600 });
  return dir;
}

export type Hand = {
  child: ChildProcess;
  /** Resolves with the exit code when the process ends. */
  exited: Promise<number | null>;
  /** Stop it the way a user would (Ctrl-C), and wait. */
  stop: () => Promise<void>;
  /** Cut it off at once, no goodbye. */
  kill: () => Promise<void>;
};

/** `anybot join <address> <code>` in a folder of its own: the fake second computer. */
export async function startHand(
  url: string,
  code: string,
  dir: string,
): Promise<Hand> {
  const addr = new URL(url).host;
  const child = spawn(BIN, ["join", addr, code, "--data", dir], {
    stdio: ["ignore", "pipe", "inherit"],
  });
  const exited = new Promise<number | null>((resolve) =>
    child.once("exit", (c) => resolve(c)),
  );
  await new Promise<void>((resolve, reject) => {
    let out = "";
    child.once("exit", () => reject(new Error(`join failed: ${out}`)));
    child.stdout?.on("data", (d: Buffer) => {
      out += d.toString();
      if (out.includes("paired with")) resolve();
    });
  });
  const end = (signal: NodeJS.Signals) => async () => {
    if (child.exitCode === null) child.kill(signal);
    await exited;
  };
  return { child, exited, stop: end("SIGTERM"), kill: end("SIGKILL") };
}

/** A hand joined to the host `context` is signed in to (its address is the context's base URL). */
export async function joinHand(
  context: BrowserContext,
  url: string,
  dir: string,
): Promise<Hand> {
  const res = await context.request.post("/api/machines/pair-code", {
    data: {},
  });
  const { code } = (await res.json()) as { code: string };
  return startHand(url, code, dir);
}

export { startServer, type TestServer };

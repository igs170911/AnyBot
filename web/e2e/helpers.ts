import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";
import type { BrowserContext, Page } from "@playwright/test";

export const PASSWORD = "e2e-password-123";
export const SCREENS = path.resolve(
  import.meta.dirname,
  "../../target/screens",
);

/** Log in through the API; the context keeps the session cookie. */
export async function login(context: BrowserContext) {
  const state = await context.request.get("/api/auth/state");
  const { password_set } = (await state.json()) as { password_set: boolean };
  const path = password_set ? "/api/auth/login" : "/api/auth/setup";
  const res = await context.request.post(path, {
    data: { password: PASSWORD },
  });
  if (!res.ok()) throw new Error(`login failed: ${res.status()}`);
}

export async function openDiagnostics(page: Page) {
  await page.goto("/#/manage/system");
  await page.getByText("診斷", { exact: true }).click();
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
      const m = out.match(/網址 (http:\/\/\S+)/);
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

import { existsSync } from "node:fs";
import path from "node:path";
import { defineConfig } from "@playwright/test";

/** Where a system Chromium or Chrome may be; the first one that exists is used. */
const BROWSERS = [
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
  "/usr/bin/google-chrome",
  "/usr/bin/google-chrome-stable",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
];

/** Browsers are never downloaded: this finds the system one or stops with a list of where it looked. */
function systemBrowser(): string {
  const found = BROWSERS.find((p) => existsSync(p));
  if (!found) {
    throw new Error(
      `e2e: no system Chromium or Chrome found. Looked for:\n  ${BROWSERS.join("\n  ")}\nInstall one of them (browsers are never downloaded).`,
    );
  }
  return found;
}

export default defineConfig({
  testDir: "e2e",
  workers: 1,
  fullyParallel: false,
  timeout: 30_000,
  // tests that cost money (Grok) are tagged @paid and run only by scripts/paid-tests.sh
  grepInvert: process.env.E2E_PAID ? undefined : /@paid/,
  // other builds on the same machine can slow a page load past the default 5 s
  expect: { timeout: 10_000 },
  // the second reporter fails the run when a spec leaves shared state changed
  reporter: [["list"], ["./e2e/stateGuard.reporter.ts"]],
  outputDir: path.resolve(import.meta.dirname, "../target/e2e-results"),
  use: {
    screenshot: "only-on-failure",
    // a failure keeps a trace (target/e2e-results/*/trace.zip) showing which
    // step was slow; open it with `npm exec --no -- playwright show-trace`
    trace: "retain-on-failure",
    baseURL: process.env.E2E_URL,
    launchOptions: {
      executablePath: systemBrowser(),
      args: ["--no-sandbox"],
    },
  },
});

import path from "node:path";
import { defineConfig } from "@playwright/test";

/** Browsers are not downloaded: the system Chromium is used. */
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
      executablePath: "/usr/bin/chromium",
      args: ["--no-sandbox"],
    },
  },
});

import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.ts"],
    environment: "jsdom",
    setupFiles: ["src/i18n/preload.testutil.ts"],
    // the pixel-bot test renders every shape; on a busy machine 5 s is not enough
    testTimeout: 20000,
    // `make coverage` (scripts/coverage.sh): line coverage of web/src without
    // the i18n string tables and the entry point
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      exclude: [
        "src/i18n/**",
        "src/main.tsx",
        "src/**/*.test.{ts,tsx}",
        "src/**/*.d.ts",
        "src/**/*.testutil.ts",
      ],
      reporter: ["json-summary"],
      reportsDirectory: "../target/cov/web",
    },
  },
});

import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // other builds on the same machine can slow a test past the default 5 s
    testTimeout: 15_000,
    include: ["src/**/*.test.{ts,tsx}"],
    environment: "jsdom",
  },
});

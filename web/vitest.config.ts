import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["src/**/*.test.{ts,tsx}"],
    environment: "jsdom",
    // the pixel-bot test renders every shape; on a busy machine 5 s is not enough
    testTimeout: 20000,
  },
});

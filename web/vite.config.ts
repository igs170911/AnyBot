import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

/** KaTeX lists woff2, woff and ttf for each font; every browser we target reads woff2, so drop the rest. */
function katexWoff2Only(): Plugin {
  return {
    name: "katex-woff2-only",
    enforce: "pre",
    transform(code, id) {
      if (!id.includes("katex") || !id.endsWith(".css")) return null;
      return code.replace(
        /,url\([^)]*\.(?:woff|ttf)\)\s*format\("[^"]*"\)/g,
        "",
      );
    },
  };
}

export default defineConfig({
  plugins: [katexWoff2Only(), react()],
  server: { proxy: { "/api": "http://127.0.0.1:7700" } },
});

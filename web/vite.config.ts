import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { swPrecache } from "./swPlugin.ts";
import { inlineTouchIcon } from "./touchIconPlugin.ts";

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

/**
 * Mermaid's elk layout and the cytoscape layouts (architecture diagrams, and
 * mermaid mind maps, which markmap draws instead) are about 2 MB we never use:
 * they resolve to a stub that throws, so such a diagram shows its source.
 */
const UNBUNDLED =
  /^(elkjs|cytoscape|cytoscape-cose-bilkent|cytoscape-fcose)(\/|$)/;
const STUB = "\0anybot-unbundled-layout";

export function dropUnusedLayouts(): Plugin {
  return {
    name: "drop-unused-mermaid-layouts",
    enforce: "pre",
    resolveId(id) {
      return UNBUNDLED.test(id) ? STUB : null;
    },
    load(id) {
      if (id !== STUB) return null;
      return 'export default function unbundled() { throw new Error("This diagram layout is not bundled"); }';
    },
  };
}

export default defineConfig({
  plugins: [
    dropUnusedLayouts(),
    katexWoff2Only(),
    react(),
    inlineTouchIcon(),
    swPrecache(),
  ],
  server: { proxy: { "/api": "http://127.0.0.1:7700" } },
  build: {
    // The first screen is about 670 kB (about 200 kB gzip). The bigger pieces
    // (charts, mermaid) load only when a reply draws one; they cannot be split
    // further, so warn only above them.
    chunkSizeWarningLimit: 800,
  },
});

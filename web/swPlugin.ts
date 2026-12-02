import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import type { Plugin } from "vite";

/** Files besides the page's own scripts and styles that the worker keeps for offline start. */
const EXTRA = ["/index.html"];

/**
 * Emits `sw.js` from `sw/sw.js`, with the list of files the page needs to
 * start (read from the built index.html) and a build id made from that list.
 * Heavy lazy chunks (diagrams, math) are not listed: the worker caches them
 * the first time they are used.
 */
export function swPrecache(): Plugin {
  return {
    name: "sw-precache",
    apply: "build",
    enforce: "post",
    generateBundle(_options, bundle) {
      const page = bundle["index.html"];
      if (!page || page.type !== "asset") return;
      const html = String(page.source);
      const linked = [
        ...html.matchAll(/(?:src|href)="(\/assets\/[^"]+)"/g),
      ].map((m) => m[1] as string);
      const list = [...new Set([...EXTRA, ...linked])];
      const build = createHash("sha256")
        .update(html)
        .update(list.join("\n"))
        .digest("hex")
        .slice(0, 12);
      const template = readFileSync(
        path.resolve(import.meta.dirname, "sw/sw.js"),
        "utf8",
      );
      this.emitFile({
        type: "asset",
        fileName: "sw.js",
        source: template
          .replace('"%BUILD%"', JSON.stringify(build))
          .replace('"%PRECACHE%"', JSON.stringify(list)),
      });
    },
  };
}

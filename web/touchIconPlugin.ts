import { readFileSync } from "node:fs";
import path from "node:path";
import type { Plugin } from "vite";

const LINK = 'rel="apple-touch-icon" href="/apple-touch-icon.png"';

/**
 * Writes the iPhone home-screen icon into the page itself. iOS downloads that
 * icon outside the page, and there it refuses AnyBot's own certificate even
 * after the user accepted it in Safari; the home screen then shows a letter.
 */
export function inlineTouchIcon(): Plugin {
  return {
    name: "inline-touch-icon",
    transformIndexHtml(html) {
      if (!html.includes(LINK))
        throw new Error(`index.html must contain ${LINK}`);
      const png = readFileSync(
        path.resolve(import.meta.dirname, "public/apple-touch-icon.png"),
      );
      return html.replace(
        LINK,
        `rel="apple-touch-icon" href="data:image/png;base64,${png.toString("base64")}"`,
      );
    },
  };
}

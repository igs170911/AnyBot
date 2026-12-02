// Draws the app icons from the pixel-bot sprite and writes PNGs to public/.
// Run once (`node scripts/make-icons.mjs`) and commit the result; it needs the
// system Chromium (the same one the e2e specs use) and no network.
import { writeFileSync } from "node:fs";
import path from "node:path";
import { chromium } from "@playwright/test";
import { createServer } from "vite";

const out = path.resolve(import.meta.dirname, "../public");
const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true },
  appType: "custom",
  logLevel: "silent",
});
const { sprite } = await vite.ssrLoadModule("/src/avatar/pix.ts");
const cells = sprite({ shape: "gem", color: "#6fd0c0", state: "idle" });
await vite.close();

/** The bot face on a dark square. `face` is the share of the side it takes (maskable keeps within 80%). */
function svg(size, face) {
  const crop = 18;
  const pad = (size * (1 - face)) / 2;
  const rects = cells
    .map(
      (c) =>
        `<rect x="${c.x}" y="${c.y}" width="1" height="1" fill="${c.fill}"/>`,
    )
    .join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
<rect width="${size}" height="${size}" fill="#25221f"/>
<svg x="${pad}" y="${pad}" width="${size - 2 * pad}" height="${size - 2 * pad}" viewBox="4 6 ${crop} ${crop}" shape-rendering="crispEdges">${rects}</svg>
</svg>`;
}

const icons = [
  ["icon-192.png", 192, 0.7],
  ["icon-512.png", 512, 0.7],
  ["icon-maskable-512.png", 512, 0.58],
  ["apple-touch-icon.png", 180, 0.7],
];
const browser = await chromium.launch({
  executablePath: "/usr/bin/chromium",
  args: ["--no-sandbox"],
});
for (const [name, size, face] of icons) {
  const page = await browser.newPage({
    viewport: { width: size, height: size },
  });
  await page.setContent(`<body style="margin:0">${svg(size, face)}</body>`);
  writeFileSync(path.join(out, name), await page.screenshot());
  await page.close();
}
await browser.close();

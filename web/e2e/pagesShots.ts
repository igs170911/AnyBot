import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page } from "@playwright/test";
import { SCREENS } from "./helpers";

/** The three looks every page is photographed in (docs/UI.md 第十一節). */
export const VARIANTS = [
  { tag: "1440", width: 1440, height: 900, scheme: "light" },
  { tag: "1440-dark", width: 1440, height: 900, scheme: "dark" },
  { tag: "390", width: 390, height: 844, scheme: "light" },
] as const;

export const DIR = path.join(SCREENS, "pages");

/** File names taken so far, per look, for the overview sheets. */
export const taken: Record<string, string[]> = {
  "1440": [],
  "1440-dark": [],
  "390": [],
};

/**
 * Photograph one page in every look: `open` brings the page to the state,
 * and nothing may scroll sideways in any look.
 */
export async function shootAll(
  page: Page,
  name: string,
  open: () => Promise<unknown>,
) {
  mkdirSync(DIR, { recursive: true });
  for (const v of VARIANTS) {
    await page.setViewportSize({ width: v.width, height: v.height });
    await page.emulateMedia({ colorScheme: v.scheme });
    await open();
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(500);
    const wide = await page.evaluate(
      () =>
        document.documentElement.scrollWidth >
        document.documentElement.clientWidth,
    );
    expect(wide, `${name} at ${v.tag}`).toBe(false);
    const file = `${name}-${v.tag}.png`;
    await page.screenshot({ path: path.join(DIR, file) });
    taken[v.tag]?.push(file);
  }
}

const SHEETS = [
  { tag: "1440", file: "overview-light.png", cols: 4 },
  { tag: "1440-dark", file: "overview-dark.png", cols: 4 },
  { tag: "390", file: "overview-phone.png", cols: 8 },
] as const;

/** One sheet per look with every page side by side, to compare margins and headers. */
export async function writeOverviews(page: Page) {
  for (const s of SHEETS) {
    const cells = (taken[s.tag] ?? [])
      .map(
        (f) => `<figure><img src="${f}"><figcaption>${f}</figcaption></figure>`,
      )
      .join("");
    const html = `<!doctype html><meta charset="utf-8"><style>
body{margin:0;padding:16px;background:#888;font:12px sans-serif;color:#fff}
.g{display:grid;grid-template-columns:repeat(${s.cols},1fr);gap:12px}
figure{margin:0}img{width:100%;border:1px solid #333}</style><div class="g">${cells}</div>`;
    const htmlFile = path.join(DIR, `${s.file}.html`);
    writeFileSync(htmlFile, html);
    await page.setViewportSize({ width: 1800, height: 1200 });
    await page.goto(`file://${htmlFile}`);
    await page.waitForLoadState("load");
    await page.screenshot({ path: path.join(DIR, s.file), fullPage: true });
  }
}

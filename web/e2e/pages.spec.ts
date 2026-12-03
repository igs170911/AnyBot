import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** Every route, once at desktop and once at phone width (docs/UI.md 第十一節). */
const ROUTES: { name: string; hash: string }[] = [
  { name: "chat", hash: "/" },
  { name: "files", hash: "/outputs" },
  { name: "tasks", hash: "/activity" },
  { name: "usage", hash: "/usage" },
  { name: "manage-bots", hash: "/manage/bot" },
  { name: "manage-bot", hash: "/manage/bot/default" },
  { name: "manage-models", hash: "/manage/models" },
  { name: "manage-skills", hash: "/manage/skills" },
  { name: "manage-machines", hash: "/manage/machines" },
  { name: "manage-security", hash: "/manage/security" },
  { name: "manage-system", hash: "/manage/system" },
  { name: "design", hash: "/design" },
];
const SIZES = [
  { tag: "1440", width: 1440, height: 900 },
  { tag: "390", width: 390, height: 844 },
];

test("every_page_at_desktop_and_phone_width", async ({ page, context }) => {
  test.setTimeout(120_000);
  await login(context);
  const dir = path.join(SCREENS, "pages");
  mkdirSync(dir, { recursive: true });
  const shots: string[] = [];
  for (const size of SIZES) {
    await page.setViewportSize({ width: size.width, height: size.height });
    for (const r of ROUTES) {
      await page.goto(`/#${r.hash}`);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(500);
      // no page may scroll sideways
      const wide = await page.evaluate(
        () =>
          document.documentElement.scrollWidth >
          document.documentElement.clientWidth,
      );
      expect(wide, `${r.name} at ${size.tag}`).toBe(false);
      const file = `${r.name}-${size.tag}.png`;
      await page.screenshot({ path: path.join(dir, file) });
      shots.push(file);
    }
  }
  // one overview sheet of all of them, to see the margins and headers side by side
  const cell = (f: string) =>
    `<figure><img src="${f}"><figcaption>${f}</figcaption></figure>`;
  const html = `<!doctype html><meta charset="utf-8"><style>
body{margin:0;padding:16px;background:#ddd;font:12px sans-serif}
.g{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}
figure{margin:0}img{width:100%;border:1px solid #999}</style>
<div class="g">${shots.map(cell).join("")}</div>`;
  writeFileSync(path.join(dir, "index.html"), html);
  await page.setViewportSize({ width: 1800, height: 1200 });
  await page.goto(`file://${path.join(dir, "index.html")}`);
  await page.waitForLoadState("load");
  await page.screenshot({
    path: path.join(dir, "overview.png"),
    fullPage: true,
  });
});

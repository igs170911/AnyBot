import { copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The file preview, more formats: Word, PowerPoint (with and without LibreOffice), PDF, SVG, zip, notebook. */

const ROOT = path.resolve(import.meta.dirname, "../..");
const DIR = path.join(ROOT, "target/e2e-preview-data");
const WORK = path.join(ROOT, "target/e2e-preview-work");
const FIXTURES = path.join(ROOT, "crates/server/tests/fixtures");
const FILES = [
  "memo.docx",
  "deck.pptx",
  "pages.pdf",
  "logo.svg",
  "bundle.zip",
  "sales.ipynb",
];

const script = (s: { results: number }): Move =>
  s.results === 0
    ? {
        call: FILES.map((f) => ({ name: "send_file", args: { path: f } })),
      }
    : { say: "檔案都放進聊天了。" };

async function setup(browser: Browser) {
  for (const d of [DIR, WORK]) {
    rmSync(d, { recursive: true, force: true });
    mkdirSync(d, { recursive: true });
  }
  writeFileSync(`${DIR}/master.key`, "ef".repeat(32), { mode: 0o600 });
  for (const f of FILES)
    copyFileSync(path.join(FIXTURES, f), path.join(WORK, f));
  // a stand-in for LibreOffice: it answers every conversion with a three-page PDF
  const soffice = path.join(WORK, "fake-soffice.sh");
  writeFileSync(
    soffice,
    `#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ "$1" = "--outdir" ]; then out="$2"; fi; shift; done\nbase=$(basename "$1"); cp '${path.join(FIXTURES, "pages.pdf")}' "$out/\${base%.*}.pdf"\n`,
    { mode: 0o755 },
  );
  const server = await startServer(DIR);
  const svc = await loopService((s): Move => script(s));
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
  await login(context);
  const bot = await loopBot(context, "預覽Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": WORK,
    "bot.permission_mode": "allow_all",
  });
  return { server, svc, context, bot, soffice };
}

async function openCard(page: import("@playwright/test").Page, name: string) {
  await page.locator(".fc").getByRole("button", { name, exact: true }).click();
  return page.getByRole("dialog", { name });
}

async function close(dialog: import("@playwright/test").Locator) {
  await dialog.getByRole("button", { name: "關閉" }).click();
}

// FR-out-6
test("Word, PowerPoint, PDF, SVG, zip and notebook files open in the page", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const { server, svc, context, bot, soffice } = await setup(browser);
  try {
    const page = await context.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("把檔案給我");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".fc")).toHaveCount(FILES.length);

    // Word: drawn by docx-preview
    let d = await openCard(page, "memo.docx");
    await expect(d.locator(".docx-wrapper")).toBeVisible();
    await expect(d).toContainText("AnyBot Word Memo");
    await page.screenshot({ path: `${SCREENS}/preview-docx.png` });
    await close(d);

    // PowerPoint without LibreOffice: the text of each page
    await page.request.put("/api/settings/files.office_command", {
      data: { value: "off" },
    });
    d = await openCard(page, "deck.pptx");
    await expect(d).toContainText("Quarterly review");
    await expect(d).toContainText("LibreOffice");
    await expect(d.locator(".fp-slides li")).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/preview-pptx-text.png` });
    await close(d);

    // with LibreOffice (a stand-in): the converted PDF, one canvas a page
    await page.request.put("/api/settings/files.office_command", {
      data: { value: soffice },
    });
    d = await openCard(page, "deck.pptx");
    await expect(d.locator("canvas.fp-pdf-page")).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/preview-pptx-pdf.png` });
    await close(d);

    // a PDF: every page, not only the first
    d = await openCard(page, "pages.pdf");
    await expect(d.locator("canvas.fp-pdf-page")).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/preview-pdf.png` });
    await close(d);

    // SVG: a picture; its script never runs, and the source is behind the switch
    d = await openCard(page, "logo.svg");
    await expect(d.locator("img.fp-image")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/preview-svg.png` });
    expect(await page.evaluate(() => "__svgRan" in window)).toBe(false);
    expect(await page.title()).not.toContain("SVG SCRIPT RAN");
    await d.getByRole("button", { name: "看原始碼" }).click();
    await expect(d).toContainText("<script>");
    await close(d);
    // opened on its own the script does not run either
    const list = await (await page.request.get("/api/files")).json();
    const svg = list.files.find((f: { name: string }) => f.name === "logo.svg");
    const tab = await context.newPage();
    await tab.goto(`/api/files/${svg.id}/content?view=1`);
    await tab.waitForTimeout(500);
    expect(await tab.evaluate(() => "__svgRan" in window)).toBe(false);
    await tab.close();

    // zip: names and sizes
    d = await openCard(page, "bundle.zip");
    await expect(d.locator("td", { hasText: "src/main.rs" })).toBeVisible();
    await expect(d).toContainText("4 項");
    await page.screenshot({ path: `${SCREENS}/preview-zip.png` });
    await close(d);

    // notebook: markdown, code, text and picture output
    d = await openCard(page, "sales.ipynb");
    await expect(
      d.getByRole("heading", { name: "Sales notebook" }),
    ).toBeVisible();
    await expect(
      d.locator(".fp-nb-out", { hasText: "total = 42" }),
    ).toBeVisible();
    await expect(d.locator(".fp-nb img")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/preview-ipynb.png` });
    await close(d);

    // a phone: the PDF is drawn page by page
    await page.setViewportSize({ width: 390, height: 844 });
    d = await openCard(page, "pages.pdf");
    await expect(d.locator("canvas.fp-pdf-page")).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/preview-pdf-phone.png` });
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
  } finally {
    await svc.stop();
    await server.stop();
  }
});

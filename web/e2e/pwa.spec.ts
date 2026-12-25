import { expect, type Page, test } from "@playwright/test";
import { login, phoneHome, SCREENS } from "./helpers";

const DESKTOP = { width: 1440, height: 900 };
const IPHONE =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1";

/** What Chrome does when the page can be installed: hand over a prompt. */
async function offerInstallPrompt(page: Page) {
  await page.evaluate(() => {
    const e = new Event("beforeinstallprompt", { cancelable: true });
    Object.assign(e, {
      prompt: async () => {
        (window as unknown as { asked: boolean }).asked = true;
      },
      userChoice: Promise.resolve({ outcome: "accepted" }),
    });
    window.dispatchEvent(e);
  });
}

test("manifest_and_icons_are_served", async ({ page }) => {
  await page.goto("/");
  const href = await page.locator('link[rel="manifest"]').getAttribute("href");
  expect(href).toBe("/manifest.webmanifest");
  const res = await page.request.get("/manifest.webmanifest");
  expect(res.headers()["content-type"]).toContain("application/manifest+json");
  const m = (await res.json()) as {
    name: string;
    display: string;
    start_url: string;
    icons: { src: string; sizes: string; purpose?: string }[];
  };
  expect([m.name, m.display, m.start_url]).toEqual([
    "AnyBot",
    "standalone",
    "/",
  ]);
  expect(m.icons.map((i) => i.sizes)).toEqual([
    "192x192",
    "512x512",
    "512x512",
  ]);
  expect(m.icons.some((i) => i.purpose === "maskable")).toBe(true);
  for (const src of [...m.icons.map((i) => i.src), "/apple-touch-icon.png"]) {
    const r = await page.request.get(src);
    expect(r.headers()["content-type"], src).toBe("image/png");
  }
  const sw = await page.request.get("/sw.js");
  expect(sw.headers()["cache-control"]).toBe("no-cache");
});

// iOS downloads the home-screen icon outside the page and refuses our own
// certificate there, so the page has to carry the picture itself.
test("home_screen_icon_needs_no_download", async ({ page }) => {
  await page.goto("/");
  const size = await page.evaluate(async () => {
    const link = document.querySelector<HTMLLinkElement>(
      'link[rel="apple-touch-icon"]',
    );
    const icon = new Image();
    icon.src = link?.href ?? "";
    await icon.decode();
    return [new URL(icon.src).protocol, icon.width, icon.height];
  });
  expect(size).toEqual(["data:", 180, 180]);
});

test("worker_registers_and_keeps_the_shell", async ({ page }) => {
  await page.goto("/");
  const script = await page.evaluate(async () => {
    const reg = await navigator.serviceWorker.ready;
    return reg.active?.scriptURL ?? "";
  });
  expect(script).toMatch(/\/sw\.js$/);
  const cached = await page.evaluate(async () => {
    const out: string[] = [];
    for (const key of await caches.keys()) {
      for (const r of await (await caches.open(key)).keys())
        out.push(new URL(r.url).pathname);
    }
    return out;
  });
  expect(cached).toContain("/index.html");
  expect(cached.some((p) => p.startsWith("/assets/"))).toBe(true);
  expect(cached.some((p) => p.startsWith("/api/"))).toBe(false);
});

test("update_banner_reloads_the_page", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/");
  await expect(page.getByRole("navigation", { name: "側邊欄" })).toBeVisible();
  await expect(page.getByText("有新版本")).toHaveCount(0);
  await page.evaluate(() => window.__anybotPwa?.offerUpdate());
  const banner = page.getByRole("status").filter({ hasText: "有新版本" });
  await expect(banner).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/pwa-update-banner.png` });

  await banner.getByRole("button", { name: "先不要" }).click();
  await expect(banner).toHaveCount(0);

  await page.evaluate(() => window.__anybotPwa?.offerUpdate());
  await page.evaluate(() => {
    (window as unknown as { marker: number }).marker = 1;
  });
  await page.getByRole("button", { name: "點一下重新整理" }).click();
  await expect.poll(() => page.evaluate(() => "marker" in window)).toBe(false);
  await expect(banner).toHaveCount(0);
});

test("offline_screen_has_a_retry", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.route("**/api/**", (r) => r.abort());
  await page.goto("/#/");
  await expect(page.getByText("連不到主機")).toBeVisible();
  await expect(page.getByText("現在沒有回應。可能主機關機了")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/pwa-offline.png` });

  await page.unroute("**/api/**");
  await page.getByRole("button", { name: "再試一次" }).click();
  await expect(page.getByText("連不到主機")).toHaveCount(0);
  // the first page, or 「現在」 while something on this server waits
  await expect(page.getByRole("navigation", { name: "主選單" })).toBeVisible();
});

test("you_menu_installs_and_logs_out", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/");
  await page.getByRole("button", { name: "你", exact: true }).click();
  const menu = page.getByRole("menu");
  await expect(
    menu.getByRole("menuitem", { name: "安裝成 App" }),
  ).toBeVisible();
  await expect(
    menu.getByRole("menuitem", { name: "登出這台裝置" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/pwa-you-menu.png` });

  await menu.getByRole("menuitem", { name: "登出這台裝置" }).click();
  await expect(page.getByRole("button", { name: "登入" })).toBeVisible();
});

test("install_card_prompts_and_remembers_close", async ({ page, context }) => {
  await login(context);
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/");
  await expect(page.getByRole("navigation", { name: "側邊欄" })).toBeVisible();
  const card = page.getByRole("complementary", { name: "安裝成 App" });
  await expect(card).toHaveCount(0);
  await offerInstallPrompt(page);
  await expect(card).toContainText("把 AnyBot 裝成 App");
  await expect(card).toContainText(
    "有自己的視窗和 Dock 圖示，關掉也收得到通知。",
  );
  await page.screenshot({ path: `${SCREENS}/pwa-install-card.png` });

  await card.getByRole("button", { name: "安裝" }).click();
  await expect
    .poll(() =>
      page.evaluate(() => (window as unknown as { asked?: boolean }).asked),
    )
    .toBe(true);
  await expect(card).toHaveCount(0);

  await page.reload();
  await offerInstallPrompt(page);
  await expect(card).toBeVisible();
  await card.getByRole("button", { name: "先不要" }).click();
  await expect(card).toHaveCount(0);
  await page.reload();
  await offerInstallPrompt(page);
  await expect(page.getByRole("navigation", { name: "側邊欄" })).toBeVisible();
  await expect(card).toHaveCount(0);
  await page.evaluate(() => localStorage.clear());
});

test("plain_http_points_at_https", async ({ page, context }) => {
  await login(context);
  await page.addInitScript(() => {
    Object.defineProperty(window, "isSecureContext", { value: false });
  });
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/");
  await expect(page.getByRole("navigation", { name: "側邊欄" })).toBeVisible();
  await offerInstallPrompt(page);
  await expect(
    page.getByRole("complementary", { name: "安裝成 App" }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "你", exact: true }).click();
  await page.getByRole("menuitem", { name: "安裝成 App" }).click();
  const dialog = page.getByRole("dialog", {
    name: "要安裝成 App，請先打開 https",
  });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "前往系統設定" }).click();
  await expect(page).toHaveURL(/#\/manage\/system\/https$/);
});

test.describe("iphone", () => {
  test.use({ userAgent: IPHONE, viewport: { width: 390, height: 844 } });

  test("ios_sheet_teaches_add_to_home_screen", async ({ page, context }) => {
    await login(context);
    await phoneHome(page);
    const card = page.getByRole("complementary", { name: "安裝成 App" });
    await card.getByRole("button", { name: "安裝" }).click();
    const sheet = page.getByRole("dialog", { name: "把 AnyBot 加到主畫面" });
    await expect(sheet).toContainText("點下面的「分享」");
    await expect(sheet).toContainText("選「加入主畫面」");
    await expect(sheet).toContainText("從主畫面的 AnyBot 打開");
    await expect(sheet).toContainText(
      "加入主畫面後才收得到通知（iOS 16.4 以上）。",
    );
    await page.screenshot({ path: `${SCREENS}/pwa-ios-sheet.png` });
    await sheet.getByRole("button", { name: "關閉" }).click();
    await expect(sheet).toHaveCount(0);
  });
});

import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** 管理 › 系統 › 這台電腦 and the machines page (#467, FR-set-34). The real check of this computer is read; 「安裝」 is answered by the test so nothing is installed here. */

const COMMAND =
  "sudo sh -c 'DEBIAN_FRONTEND=noninteractive /usr/bin/apt-get install -y libreoffice-impress libreoffice-writer'";

async function lackingLibreOffice(page: Page) {
  // the real list of this computer, with LibreOffice made missing so the shot shows a missing row
  await page.route("**/api/system/needs", async (route) => {
    const r = await route.fetch();
    const body = await r.json();
    for (const i of body.needs.items) {
      i.state = i.id === "libreoffice" ? "missing" : "ok";
    }
    await route.fulfill({ response: r, json: body });
  });
}

// FR-set-34, FR-set-33
test("this computer: every need, why one is missing, install gives the command to copy", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  await lackingLibreOffice(page);
  let installs = 0;
  await page.route("**/api/system/needs/install", async (route) => {
    installs += 1;
    await route.fulfill({
      json: {
        ok: false,
        command: COMMAND,
        failed: null,
        needs: {
          manager: "apt-get",
          items: [
            { id: "browser", state: "ok" },
            { id: "libreoffice", state: "missing" },
          ],
        },
      },
    });
  });
  await page.goto("/#/manage/system/machine");
  const card = page.getByTestId("needs-card");
  await expect(card.getByRole("heading", { name: "這台電腦" })).toBeVisible();
  await expect(card.locator('[data-need="browser"]')).toContainText("有");
  await expect(card.locator('[data-need="libreoffice"]')).toContainText(
    "只列出每頁的字",
  );
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/needs-card-1440.png` });

  await card.getByRole("button", { name: "安裝" }).click();
  await expect(card.getByTestId("needs-command")).toContainText(
    "apt-get install -y libreoffice-impress",
  );
  expect(installs).toBe(1);
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/needs-command-1440.png` });

  await page.setViewportSize({ width: 390, height: 844 });
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/needs-card-390.png` });
});

// FR-set-34
test("the machines page says what each machine lacks", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  // this computer's real report, with two things made missing
  await page.route("**/api/machines", async (route) => {
    const r = await route.fetch();
    const body = await r.json();
    for (const m of body.machines) {
      if (!m.caps?.needs) continue;
      for (const i of m.caps.needs.items) {
        i.state = ["libreoffice", "cjk_font"].includes(i.id) ? "missing" : "ok";
      }
    }
    await route.fulfill({ response: r, json: body });
  });
  await page.goto("/#/manage/machines");
  await expect(page.getByTestId("lacks").first()).toHaveText(
    "缺：LibreOffice、中文字型（到 系統 › 這台電腦 安裝）",
  );
  await page.screenshot({ path: `${SCREENS}/needs-machines-1440.png` });
});

// FR-br-1
test("a missing browser offers the Chromium download, the same one the question card gives", async ({
  page,
  context,
}) => {
  await login(context);
  await page.setViewportSize({ width: 1440, height: 900 });
  // no Chromium is downloaded here (208 MB): the list and the download are answered by the test
  let have = false;
  await page.route("**/api/system/needs", async (route) => {
    const r = await route.fetch();
    const body = await r.json();
    for (const i of body.needs.items) {
      i.state = i.id === "browser" && !have ? "missing" : "ok";
    }
    body.chromium_mb = 209;
    await route.fulfill({ response: r, json: body });
  });
  let downloads = 0;
  await page.route("**/api/system/needs/chromium", async (route) => {
    downloads += 1;
    have = true;
    await route.fulfill({
      json: { needs: { items: [{ id: "browser", state: "ok" }] } },
    });
  });
  await page.goto("/#/manage/system/machine");
  const card = page.getByTestId("needs-card");
  const get = card.getByRole("button", { name: "下載 Chromium（約 209 MB）" });
  await expect(get).toBeVisible();
  await card.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/needs-chromium-1440.png` });
  await get.click();
  await expect(card.getByTestId("download-chromium")).toHaveCount(0);
  expect(downloads).toBe(1);
});

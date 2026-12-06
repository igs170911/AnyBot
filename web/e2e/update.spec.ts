import { createHash, createPrivateKey, sign } from "node:crypto";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

// Its own server and a local fake release server (no real release server
// exists; this one signs with the public test key only a debug build trusts).
// 「更新」 is never confirmed here: that would replace target/debug/anybot.
const dir = path.resolve(import.meta.dirname, "../../target/e2e-update");

/** The public test key (crates/update/src/keys.rs TEST_SEED) as PKCS#8. */
function testKey() {
  const seed = Buffer.from("anybot public test release key!!");
  const der = Buffer.concat([
    Buffer.from("302e020100300506032b657004220420", "hex"),
    seed,
  ]);
  return createPrivateKey({ key: der, format: "der", type: "pkcs8" });
}

/** Serve a signed `latest.json` for version `version`. */
async function releaseServer(
  version: string,
): Promise<Server & { url: string }> {
  const program = Buffer.from("a program");
  const files: Record<string, Buffer | string> = {};
  const server = createServer((req, res) => {
    const body = files[req.url ?? ""];
    res.writeHead(body === undefined ? 404 : 200);
    res.end(body ?? "missing");
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const list = JSON.stringify(
    {
      version,
      date: "2026-12-20",
      notes: {
        "zh-TW":
          "- 聊天回覆**快了一倍**\n- 手腳會跟著主機更新\n- 修好：備份資料夾寫不進去時的提醒",
        en: "- Replies are **twice as fast**\n- Hands follow the host's version\n- Fixed: the note when the backup folder cannot be written",
      },
      files: [
        {
          os: "linux",
          arch: "x86_64",
          url: `${url}/${version}/anybot-linux-x86_64`,
          sha256: createHash("sha256").update(program).digest("hex"),
          size: program.length,
        },
      ],
    },
    null,
    2,
  );
  files["/latest.json"] = list;
  files["/latest.json.sig"] = sign(null, Buffer.from(list), testKey()).toString(
    "hex",
  );
  return Object.assign(server, { url });
}

// FR-set-26
test("a check finds the new version: yellow dots, what changed, asked before updating", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(path.join(dir, "master.key"), "ef".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const release = await releaseServer("9.9.9");
  try {
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const page = await ctx.newPage();
    await page.goto("/#/manage/system/more");
    const card = page.getByTestId("update-card");
    await card.scrollIntoViewIfNeeded();
    // no source yet: nothing is asked
    await expect(card.getByText("還沒設定更新來源")).toBeVisible();
    await expect(card.getByRole("button", { name: "檢查更新" })).toBeDisabled();
    const r = await ctx.request.put("/api/settings/update.source", {
      data: { value: release.url },
    });
    expect(r.ok(), await r.text()).toBeTruthy();
    await expect(card.getByText("還沒檢查過")).toBeVisible();
    await card.getByRole("button", { name: "檢查更新" }).click();
    await expect(card.getByText("有新版本 9.9.9")).toBeVisible();
    await expect(card.getByText("快了一倍")).toBeVisible();
    // the dot by 系統 (the manage page) shows without reloading
    const nav = page.getByRole("navigation", { name: "管理" });
    await expect(nav.getByRole("img", { name: "有新版本" })).toBeVisible();
    await card.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/update-card-1440.png` });
    await card.getByRole("button", { name: "更新", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByText("更新到 9.9.9？")).toBeVisible();
    await expect(dialog.getByText(/會先備份一次/)).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/update-confirm-1440.png` });
    await dialog.getByRole("button", { name: "取消" }).click();
    await expect(dialog).toBeHidden();

    // the dot by 管理 in the chat's left column
    await page.goto("/#/");
    await expect(
      page.locator(".manage-link").getByRole("img", { name: "有新版本" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/update-dot-1440.png` });

    // a phone
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/manage/system/more");
    await page.getByTestId("update-card").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/update-card-390.png` });
    await ctx.close();
  } finally {
    release.close();
    await server.stop();
  }
});

// FR-set-27: the machines page with hands older than the host. The list is
// given to the page (hands of an older version cannot be made with one build).
test("older hands are named on the machines page and update with one press", async ({
  browser,
}) => {
  mkdirSync(dir, { recursive: true });
  writeFileSync(path.join(dir, "master.key"), "ef".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  try {
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const page = await ctx.newPage();
    const real = await (await ctx.request.get("/api/machines")).json();
    const host = real.machines[0];
    const hand = (id: number, name: string, can: boolean) => ({
      ...host,
      id,
      ref: String(id),
      name,
      is_host: false,
      version: "0.0.9",
      older: true,
      can_update: can,
      updating: false,
      caps: { ...host.caps, version: "0.0.9", updates: can },
    });
    const asked: unknown[] = [];
    await page.route("**/api/machines", (route) =>
      route.fulfill({
        json: {
          machines: [host, hand(2, "nas", true), hand(3, "pi", false)],
          host_version: real.host_version,
        },
      }),
    );
    await page.route("**/api/machines/update", (route) => {
      asked.push(route.request().postDataJSON());
      return route.fulfill({ json: { ids: [2] } });
    });
    await page.goto("/#/manage/machines");
    await expect(page.getByText(/有 2 台手腳的版本比較舊/)).toBeVisible();
    await expect(page.getByText(/pi 要到那台重跑安裝/)).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/update-machines-1440.png` });
    await page.getByRole("button", { name: "全部更新" }).click();
    await expect.poll(() => asked.length).toBe(1);
    expect(asked[0]).toEqual({ ids: [2] });
    await ctx.close();
  } finally {
    await server.stop();
  }
});

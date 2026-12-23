import { createECDH, randomBytes } from "node:crypto";
import { createServer, type IncomingHttpHeaders } from "node:http";
import type { AddressInfo } from "node:net";
import {
  type BrowserContext,
  expect,
  type Page,
  type Request,
  test,
} from "@playwright/test";
import { fakeService, login, makeBot, phoneHome, SCREENS } from "./helpers";

const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

type Hit = { path: string; headers: IncomingHttpHeaders };

/** A push service on this machine; the real ones are never called. */
async function fakePush() {
  const hits: Hit[] = [];
  const server = createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      // other programs on this machine may knock on a new port: only a push counts
      if (req.method === "POST")
        hits.push({ path: req.url ?? "", headers: req.headers });
      res.statusCode = 201;
      res.end();
    });
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  const ecdh = createECDH("prime256v1");
  ecdh.generateKeys();
  return {
    hits,
    endpoint: `http://127.0.0.1:${port}/push/device`,
    p256dh: ecdh.getPublicKey().toString("base64url"),
    auth: randomBytes(16).toString("base64url"),
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

type Push = Awaited<ReturnType<typeof fakePush>>;

/** Headless Chromium has no push service: pretend `subscribe` worked. */
async function stubSubscribe(page: Page, push: Push) {
  await page.addInitScript((p) => {
    const sub = {
      endpoint: p.endpoint,
      toJSON: () => ({
        endpoint: p.endpoint,
        keys: { p256dh: p.p256dh, auth: p.auth },
      }),
      unsubscribe: async () => true,
    };
    PushManager.prototype.subscribe = async () =>
      sub as unknown as PushSubscription;
    PushManager.prototype.getSubscription = async () => null;
  }, push);
}

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "你", exact: true }).first().click();
  await page.getByRole("menuitem", { name: /通知/ }).click();
  await expect(page.getByRole("dialog", { name: "通知" })).toBeVisible();
}

const closeDialog = (page: Page) =>
  page
    .getByRole("dialog", { name: "通知" })
    .getByRole("button", { name: "關閉" })
    .click();

/** The one sound switch, 管理 › 系統 › 通知 › 提示音, flipped without reloading, then back to the chat. */
async function flipSound(page: Page) {
  await page.evaluate(() => {
    location.hash = "#/manage/system";
  });
  await page.getByRole("switch", { name: "提示音" }).click();
  await page.evaluate(() => history.back());
  await expect(page.getByLabel("訊息")).toBeVisible();
}

async function setup(context: BrowserContext, page: Page) {
  const push = await fakePush();
  await login(context);
  await context.grantPermissions(["notifications"]);
  await stubSubscribe(page, push);
  return push;
}

test("enable_in_dialog_saves_subscription_and_test_button_sends", async ({
  page,
  context,
}) => {
  const push = await setup(context, page);
  try {
    await page.setViewportSize(DESKTOP);
    await page.goto("/#/");
    await page.getByRole("button", { name: "你", exact: true }).first().click();
    await expect(page.getByRole("menuitem", { name: /通知/ })).toContainText(
      "關閉",
    );
    await page.getByRole("menuitem", { name: /通知/ }).click();
    const dialog = page.getByRole("dialog", { name: "通知" });
    await expect(dialog).toContainText("這台裝置：");
    await expect(dialog).toContainText(
      "關掉時的通知經 Apple／Google 的推播服務送出",
    );
    await expect(
      dialog.getByRole("button", { name: /送一則測試通知/ }),
    ).toBeDisabled();

    const saved = page.waitForRequest(
      (r) => r.url().endsWith("/api/push/subscription") && r.method() === "PUT",
    );
    await dialog.getByRole("switch", { name: "在這台裝置跳系統通知" }).click();
    const body = (await saved).postDataJSON() as {
      endpoint: string;
      keys: { p256dh: string; auth: string };
    };
    expect(body.endpoint).toBe(push.endpoint);
    expect(body.keys.p256dh).toBe(push.p256dh);
    await expect(
      dialog.getByRole("switch", { name: "在這台裝置跳系統通知" }),
    ).toHaveAttribute("aria-checked", "true");
    await expect(dialog.getByLabel(/等你核准/)).toBeDisabled();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SCREENS}/notify-dialog.png` });

    // a kind can be turned off and the server remembers
    const kinds = page.waitForRequest((r) =>
      r.url().endsWith("/api/push/kinds"),
    );
    await dialog.getByRole("switch", { name: /Bot 問你問題/ }).click();
    expect((await kinds).postDataJSON()).toMatchObject({ ask: false });

    // the test button calls the API; the server posts an encrypted message to the push service
    await dialog.getByRole("button", { name: /送一則測試通知/ }).click();
    await expect(dialog).toContainText("已送出");
    await expect.poll(() => push.hits.length).toBe(1);
    const hit = push.hits[0];
    expect(hit?.headers["content-encoding"]).toBe("aes128gcm");
    expect(hit?.headers.authorization).toMatch(/^vapid t=.+,k=.+$/);
    expect(hit?.headers.ttl).toBe("86400");

    await closeDialog(page);
    await page.getByRole("button", { name: "你", exact: true }).first().click();
    await expect(page.getByRole("menuitem", { name: /通知/ })).toContainText(
      "已開啟",
    );
    await page.screenshot({ path: `${SCREENS}/notify-menu.png` });

    // the state survives a reload
    await page.reload();
    await page.getByRole("button", { name: "你", exact: true }).first().click();
    await expect(page.getByRole("menuitem", { name: /通知/ })).toContainText(
      "已開啟",
    );

    await page.getByRole("menuitem", { name: /通知/ }).click();
    // phone layout
    // (a phone shows the Bot list, which has its own 你 menu: open it again there)
    await page.setViewportSize(PHONE);
    await phoneHome(page);
    await page.getByRole("button", { name: "你", exact: true }).first().click();
    await page.getByRole("menuitem", { name: /通知/ }).click();
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SCREENS}/notify-dialog-phone.png` });
    await page.setViewportSize(DESKTOP);
    await page.getByRole("button", { name: "你", exact: true }).first().click();
    await page.getByRole("menuitem", { name: /通知/ }).click();

    // switching off removes the subscription
    const gone = page.waitForResponse(
      (r) =>
        r.url().endsWith("/api/push/subscription") &&
        r.request().method() === "DELETE",
    );
    await page.getByRole("switch", { name: "在這台裝置跳系統通知" }).click();
    await gone;
    const st = await context.request.get("/api/push/subscription");
    expect(((await st.json()) as { subscribed: boolean }).subscribed).toBe(
      false,
    );
  } finally {
    await push.stop();
  }
});

// FR-set-15
test("plain_http_asks_for_https", async ({ page, context }) => {
  await login(context);
  await page.addInitScript(() => {
    Object.defineProperty(window, "isSecureContext", { value: false });
  });
  await page.setViewportSize(DESKTOP);
  await page.goto("/#/");
  await openDialog(page);
  const dialog = page.getByRole("dialog", { name: "通知" });
  await expect(dialog).toContainText("要系統通知，請打開 https");
  await page.screenshot({ path: `${SCREENS}/notify-dialog-http.png` });
  await dialog.getByRole("button", { name: /管理 › 系統/ }).click();
  // the folded 「連線、更新、診斷」 opens on the https card
  await expect(page).toHaveURL(/#\/manage\/system\/https$/);
  await expect(page.getByRole("switch", { name: "https" })).toBeVisible();
});

test("blocked_permission_shows_how_to_unblock", async ({ page, context }) => {
  await login(context);
  await page.addInitScript(() => {
    Object.defineProperty(Notification, "permission", { get: () => "denied" });
  });
  await page.goto("/#/");
  await openDialog(page);
  await expect(page.getByRole("dialog", { name: "通知" })).toContainText(
    "瀏覽器擋住了通知",
  );
});

// FR-set-15
test("hidden_tab_counts_replies_in_the_title_and_the_server_pushes", async ({
  page,
  context,
}) => {
  const svc = await fakeService({
    say: "好，整理好了：三家方案比較",
    delay: 800,
  });
  const push = await setup(context, page);
  try {
    const botId = await makeBot(context, "通知小研", [svc]);
    await page.addInitScript(() => {
      const w = window as unknown as { __vis: string };
      w.__vis = "visible";
      Object.defineProperty(document, "visibilityState", {
        get: () => w.__vis,
      });
      Object.defineProperty(document, "hidden", {
        get: () => w.__vis === "hidden",
      });
    });
    await page.setViewportSize(DESKTOP);
    await page.goto(`/#/chat/${botId}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const threadId = Number(page.url().split("/").pop());
    // subscribe this device from the dialog
    await openDialog(page);
    await page.getByRole("switch", { name: "在這台裝置跳系統通知" }).click();
    await expect(
      page.getByRole("switch", { name: "在這台裝置跳系統通知" }),
    ).toHaveAttribute("aria-checked", "true");
    await closeDialog(page);

    // while visible and looking at the thread the page says so
    const seen = (r: Request) =>
      r.url().endsWith("/api/push/presence") && r.method() === "PUT";
    const beat = page.waitForRequest(
      (r) =>
        seen(r) &&
        (r.postDataJSON() as { thread_id: number | null }).thread_id ===
          threadId,
    );
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await beat;

    await page.getByLabel("訊息").fill("整理一下");
    await page.getByLabel("訊息").press("Enter");
    const hidden = page.waitForRequest(
      (r) =>
        seen(r) &&
        (r.postDataJSON() as { thread_id: number | null }).thread_id === null,
    );
    await page.evaluate(() => {
      (window as unknown as { __vis: string }).__vis = "hidden";
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await hidden;
    await expect(page).toHaveTitle(/^\(1\) .+ · 通知小研$/);
    // the server pushed the finished answer to the device that was not looking
    await expect.poll(() => push.hits.length).toBe(1);
    expect(push.hits[0]?.headers.topic).toBe(`bot-${botId}`);

    // coming back clears the count
    await page.evaluate(() => {
      (window as unknown as { __vis: string }).__vis = "visible";
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await expect(page).toHaveTitle(/^[^(].* · 通知小研$/);

    // the 提示音 switch on 管理 › 系統 turns the count off
    await flipSound(page);
    await page.evaluate(() => {
      (window as unknown as { __vis: string }).__vis = "hidden";
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await page.getByLabel("訊息").fill("再來一次");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".reply .text").last()).toContainText("整理好了");
    await expect(page.locator(".reply")).toHaveCount(2);
    await expect(page).toHaveTitle(/^[^(].* · 通知小研$/);
  } finally {
    await push.stop();
    await svc.stop();
  }
});

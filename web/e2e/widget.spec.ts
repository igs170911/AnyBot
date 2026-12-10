import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const WIDGET = `<div style="padding:var(--s2);font-family:var(--font-ui);color:var(--ink)">
<div style="display:flex;gap:var(--s1)">
<button id="a" onclick="show('a')" style="padding:var(--s1) var(--s2);border:1px solid var(--line);border-radius:var(--r1);background:var(--card);color:var(--ink)">方案 A</button>
<button id="b" onclick="show('b')" style="padding:var(--s1) var(--s2);border:1px solid var(--line);border-radius:var(--r1);background:var(--card);color:var(--ink)">方案 B</button>
<button id="pick" onclick="anybot.send('選 B')" style="padding:var(--s1) var(--s2);border:1px solid var(--acc);border-radius:var(--r1);background:var(--acc-soft);color:var(--ink)">就選 B</button>
</div>
<svg width="220" height="60"><rect id="bar" x="0" y="10" width="80" height="40" fill="var(--acc)"/></svg>
<p id="text" style="color:var(--sub)">目前顯示方案 A</p>
</div>
<script>
function show(k){document.getElementById('text').textContent='目前顯示方案 '+k.toUpperCase();document.getElementById('bar').setAttribute('width',k==='a'?80:180)}
</script>`;

const REPLY = `兩個方案比較如下：\n\n\`\`\`widget\n${WIDGET}\n\`\`\`\n\n選好告訴我。`;

// FR-chat-23
test("widget_block_is_interactive_and_can_send_a_choice", async ({
  page,
  context,
}) => {
  const svc = await fakeService({
    sequence: [REPLY, "好的，選 B。", "好的，選 B。"],
  });
  try {
    await login(context);
    await makeBot(context, "互動甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.emulateMedia({ colorScheme: "light" });
    await page.goto("/#/");
    await page
      .getByRole("navigation", { name: "側邊欄" })
      .getByRole("link", { name: "互動甲" })
      .click();
    const box = page.getByLabel("訊息");
    await box.fill("比較一下");
    await box.press("Enter");

    const frame = page.frameLocator("iframe.md-widget-frame");
    await expect(frame.locator("#text")).toHaveText("目前顯示方案 A", {
      timeout: 15_000,
    });
    // the frame grows to its content: no inner scrollbar
    const iframe = page.locator("iframe.md-widget-frame");
    await expect
      .poll(async () => (await iframe.boundingBox())?.height ?? 0)
      .toBeGreaterThan(100);
    await frame.locator("#b").click();
    await expect(frame.locator("#text")).toHaveText("目前顯示方案 B");
    await expect(frame.locator("#bar")).toHaveAttribute("width", "180");
    await page.screenshot({ path: `${SCREENS}/widget-light.png` });

    // dark: the theme variables follow without reloading the frame
    await page.emulateMedia({ colorScheme: "dark" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(frame.locator("#text")).toHaveText("目前顯示方案 B");
    await page.screenshot({ path: `${SCREENS}/widget-dark.png` });

    await frame.locator("#pick").click();
    await expect(
      page.locator(".chat-col").getByText("選 B", { exact: true }),
    ).toBeVisible({ timeout: 15_000 });
    await expect(
      page.locator(".chat-col").getByText("好的，選 B。"),
    ).toBeVisible({
      timeout: 15_000,
    });
  } finally {
    await svc.stop();
  }
});

const KIT = `<ab-grid cols="3">
<ab-stat label="粉絲" value="1,204" delta="+12%"></ab-stat>
<ab-stat label="貼文" value="18" delta="-2"></ab-stat>
<ab-card title="百日計畫"><ab-progress value="18" max="100"></ab-progress><ab-badge tone="ok">進行中</ab-badge></ab-card>
</ab-grid>
<ab-chart type="bar" title="每日觸及">{"labels":["一","二","三","四","五"],"series":[{"name":"觸及","values":[120,340,260,510,430]}]}</ab-chart>
<ab-steps><li done>寫草稿</li><li now>截圖確認</li><li>發文</li></ab-steps>
<ab-grid cols="2">
<ab-choice id="v1" title="第一版" send="用第一版">軟體寫了十年，派 AI 小弟去上班。</ab-choice>
<ab-choice id="v2" title="第二版" send="用第二版">看 AI 在各行各業能做到哪裡。</ab-choice>
</ab-grid>`;

// FR-chat-23: the kit's parts draw in the theme and a choice card answers for the person
test("widget_kit_parts_draw_and_a_choice_card_sends_its_words", async ({
  page,
  context,
}) => {
  const reply = `兩版簡介和目前的數字：\n\n\`\`\`widget\n${KIT}\n\`\`\``;
  const svc = await fakeService({
    sequence: [reply, "好，用第二版。", "好，用第二版。"],
  });
  try {
    await login(context);
    await makeBot(context, "元件甲", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.emulateMedia({ colorScheme: "light" });
    await page.goto("/#/");
    await page
      .getByRole("navigation", { name: "側邊欄" })
      .getByRole("link", { name: "元件甲" })
      .click();
    const box = page.getByLabel("訊息");
    await box.fill("給我看");
    await box.press("Enter");

    const frame = page.frameLocator("iframe.md-widget-frame");
    await expect(frame.locator(".ab-stat-value").first()).toHaveText("1,204", {
      timeout: 15_000,
    });
    await expect(frame.locator("ab-chart rect")).toHaveCount(5);
    await expect(frame.locator(".ab-progress-fill")).toHaveAttribute(
      "style",
      /width: 18%/,
    );
    const iframe = page.locator("iframe.md-widget-frame");
    await expect
      .poll(async () => (await iframe.boundingBox())?.height ?? 0)
      .toBeGreaterThan(300);
    await iframe.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/widget-kit-light.png` });
    await page.emulateMedia({ colorScheme: "dark" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await page.screenshot({ path: `${SCREENS}/widget-kit-dark.png` });

    await frame.locator("#v2").click();
    await expect(frame.locator("#v2")).toHaveAttribute("data-picked", "");
    await expect(
      page.locator(".chat-col").getByText("用第二版", { exact: true }),
    ).toBeVisible({ timeout: 15_000 });
  } finally {
    await svc.stop();
  }
});

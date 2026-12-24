import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** An answer the way people take it in: numbers, charts, a table, a flow and a real picture from the web. */

const PAGE = "https://nodejs.org/en";
const ANSWER = `**結論：選 B 方案，三年省 12.6 萬。** 用電量從六月開始明顯上升，冷氣佔了將近一半。

\`\`\`widget
<ab-grid cols="3"><ab-stat label="全年電費" value="18.4 萬" delta="+12%"></ab-stat><ab-stat label="最高月份" value="8 月"></ab-stat><ab-stat label="可省" value="4.2 萬/年" delta="-23%"></ab-stat></ab-grid>
\`\`\`

## 每月用電

\`\`\`chart
{"title":{"text":"每月用電（度）"},"xAxis":{"type":"category","data":["1月","2月","3月","4月","5月","6月","7月","8月","9月","10月","11月","12月"]},"yAxis":{"type":"value"},"series":[{"name":"2024","type":"bar","data":[320,300,310,340,420,610,780,820,690,450,340,330]},{"name":"2025","type":"line","data":[340,320,330,390,480,690,860,910,740,480,360,350]}]}
\`\`\`

## 錢花在哪

\`\`\`chart
{"series":[{"type":"pie","data":[{"name":"冷氣","value":46},{"name":"冰箱","value":18},{"name":"照明","value":14},{"name":"熱水器","value":13},{"name":"其他","value":9}]}]}
\`\`\`

## 三個方案

| 方案 | 前期費用 | 每年省 | 回本 | 適合 |
|---|---|---|---|---|
| A 換燈具 | 12,000 | 6,500 | 1.8 年 | 租屋 |
| **B 換變頻冷氣** | 68,000 | 42,000 | 1.6 年 | 自有住宅 |
| C 裝太陽能 | 320,000 | 51,000 | 6.3 年 | 有屋頂 |

> [!TIP]
> 六月前換冷氣，還能申請補助。

## 怎麼做

\`\`\`mermaid
flowchart LR
  A[量現在的用電] --> B[比三家報價] --> C{有補助嗎}
  C -->|有| D[先申請] --> E[安裝]
  C -->|沒有| E
\`\`\`

1. 先看電費單
2. 找三家報價

\`\`\`next
幫我找三家報價
只看不用施工的
\`\`\``;

test("an_answer_with_figures_reads_well_on_a_desktop_and_a_phone", async ({
  page,
  context,
}) => {
  await login(context);
  let named = "";
  const svc = await loopService((s) => {
    if (s.results === 0)
      return { call: [{ name: "web_fetch", args: { url: PAGE } }] };
    named = /!\[[^\]]+\]\(\/api\/pictures\/\w+\)/.exec(s.toolOut)?.[0] ?? "";
    return { say: `${named}\n\n${ANSWER}` };
  });
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    const bot = await loopBot(context, "省電顧問", svc);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("電費怎麼省");
    await page.getByLabel("訊息").press("Enter");
    const reply = page.locator(".reply").last();
    await expect(reply).toContainText("找三家報價", { timeout: 30_000 });

    // the picture of the page that was read shows without a click
    expect(named).not.toBe("");
    const picture = reply.locator("img.md-img");
    await expect
      .poll(() => picture.evaluate((i: HTMLImageElement) => i.naturalWidth))
      .toBeGreaterThan(200);

    // cards stand by themselves; a chart is named by what it shows
    await expect(reply.locator(".md-diagram.widget.bare")).toBeVisible();
    await expect(
      reply.getByRole("figure", { name: "每月用電（度）" }),
    ).toBeVisible();
    const flow = reply.locator(".md-diagram.flow");
    await expect(flow.locator(".flow-node")).toHaveCount(5);
    await expect(flow.locator(".react-flow__minimap")).toHaveCount(0);

    for (const [tag, width, scheme] of [
      ["1440", 1440, "light"],
      ["390", 390, "dark"],
    ] as const) {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ width, height: 2900 });
      await page.reload();
      await expect(flow.locator(".flow-node")).toHaveCount(5);
      await expect(reply.locator(".md-chart canvas")).toHaveCount(2);
      const wide = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      );
      expect(wide).toBeLessThanOrEqual(0);
      // charts grow in; the picture is taken when they stand still
      await page.waitForTimeout(1500);
      await page.screenshot({ path: path.join(SCREENS, `figures-${tag}.png`) });
    }
    // on a phone the sideways flow runs down the page
    const first = await flow.locator(".flow-node").first().boundingBox();
    const last = await flow.locator(".flow-node").last().boundingBox();
    expect((last?.y ?? 0) - (first?.y ?? 0)).toBeGreaterThan(150);
    expect(errors).toEqual([]);
  } finally {
    await svc.stop();
  }
});

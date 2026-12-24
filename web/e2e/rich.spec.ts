import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

const RICH = `## 三種語言比較

先看結論，再看細節：

- Python：好上手
- Rust：安全又快
- Go：部署簡單

速度大約是 $t = \\frac{n}{v}$。

| 語言 | 年份 | 速度 |
|---|---|---|
| Python | 1991 | 慢 |
| Rust | 2015 | 快 |
| Go | 2009 | 快 |

\`\`\`python
def greet(name):
    return f"hello {name}"
\`\`\`

\`\`\`mermaid
graph TD
  A[提問] --> B{選語言}
  B --> C[Python]
  B --> D[Rust]
\`\`\`

\`\`\`mermaid
mindmap
  root((學習計畫))
    基礎
      語法
      工具
    進階
      專案
\`\`\`

\`\`\`chart
{"title":{"text":"每月營收"},"xAxis":{"type":"category","data":["一月","二月","三月","四月","五月","六月"]},"yAxis":{"type":"value"},"series":[{"name":"營收","type":"bar","data":[120,200,150,80,170,210]},{"name":"成本","type":"line","data":[90,110,100,70,120,130]}]}
\`\`\`

\`\`\`mermaid
sequenceDiagram
  使用者->>Bot: 提問
  Bot-->>使用者: 回答
\`\`\`

![外部](https://pics.example.test/a.png)
`;

async function ask(page: Page, text: string) {
  await page.goto("/#/");
  await page
    .getByRole("navigation", { name: "側邊欄" })
    .getByRole("link", { name: "排版甲" })
    .click();
  const box = page.getByLabel("訊息");
  await box.fill(text);
  await box.press("Enter");
}

// FR-chat-26
test("rich_reply_renders_and_external_image_waits_for_click", async ({
  page,
  context,
}) => {
  const svc = await fakeService({ rich: RICH });
  try {
    await login(context);
    await makeBot(context, "排版甲", [svc]);
    const requests: string[] = [];
    await page.route("https://pics.example.test/**", async (route) => {
      requests.push(route.request().url());
      await route.fulfill({
        contentType: "image/svg+xml",
        body: '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"/>',
      });
    });
    await page.setViewportSize({ width: 1100, height: 1500 });
    await page.emulateMedia({ colorScheme: "light" });
    await ask(page, "請排版");

    const reply = page.locator(".reply .md");
    // the first answer can take a while when the machine is busy
    await expect(reply.locator("h2")).toHaveText("三種語言比較", {
      timeout: 15_000,
    });
    await expect(reply.locator("li")).toHaveCount(3);
    // math goes through KaTeX: a fraction is drawn, not left as $...$ text
    await expect(reply.locator(".katex .mfrac")).toBeVisible();
    await expect(reply).not.toContainText("$t =");
    await expect(reply.locator("table")).toBeVisible();
    await expect(reply.locator(".md-code-lang").first()).toHaveText("python");
    await expect(reply.locator(".hljs-keyword").first()).toBeVisible();
    // flowchart: React Flow nodes and edges; so few that no map covers them
    const flow = reply.locator(".md-diagram.flow");
    await expect(flow.locator(".react-flow__node")).toHaveCount(4, {
      timeout: 15_000,
    });
    await expect(flow.locator(".react-flow__edge")).toHaveCount(3);
    await expect(flow.locator(".flow-node.diamond")).toHaveText("選語言");
    await expect(flow.locator(".react-flow__minimap")).toHaveCount(0);

    // mind map: clicking a branch's circle folds it
    const mind = reply.locator(".md-diagram.mindmap");
    const nodes = mind.locator("g.markmap-node");
    await expect(nodes).toHaveCount(6, { timeout: 15_000 });
    await expect(mind.getByText("語法")).toBeVisible();

    // chart: hovering shows the numbers
    const chart = reply.locator(".md-diagram.chart .md-chart");
    await expect(chart.locator("canvas")).toBeVisible({ timeout: 15_000 });

    // the rest stays on mermaid, coloured from the tokens
    await expect(
      reply.locator(".md-diagram.mermaid .md-mermaid-svg > svg"),
    ).toBeVisible({
      timeout: 20_000,
    });

    // an external image is a card: no request until it is clicked
    await expect(reply.getByText("外部圖片 · pics.example.test")).toBeVisible();
    expect(requests).toEqual([]);
    await page.screenshot({ path: `${SCREENS}/rich.png`, fullPage: true });

    await mind
      .locator("g.markmap-node", { hasText: "基礎" })
      .first()
      .locator("circle")
      .click();
    await expect(nodes).toHaveCount(4);
    await expect(mind.getByText("語法")).toHaveCount(0);

    // hover until the tooltip shows (a busy machine may still be drawing)
    await chart.scrollIntoViewIfNeeded();
    await expect(async () => {
      const box = await chart.boundingBox();
      if (!box) throw new Error("chart has no box");
      await page.mouse.move(box.x + 10, box.y + 10);
      await page.mouse.move(
        box.x + box.width * 0.5,
        box.y + box.height * 0.55,
        {
          steps: 4,
        },
      );
      await expect(chart.getByText("營收")).toBeVisible({ timeout: 1_000 });
    }).toPass({ timeout: 15_000 });
    await expect(chart.getByText("成本")).toBeVisible();

    await page.setViewportSize({ width: 1440, height: 900 });
    await flow.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/rich-1440.png` });
    await chart.scrollIntoViewIfNeeded();
    const box2 = await chart.boundingBox();
    if (box2)
      await page.mouse.move(
        box2.x + box2.width * 0.6,
        box2.y + box2.height * 0.55,
      );
    await page.screenshot({ path: `${SCREENS}/rich-chart.png` });

    await page.emulateMedia({ colorScheme: "dark" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(
      reply.locator(".md-diagram.mermaid .md-mermaid-svg > svg"),
    ).toBeVisible();
    await flow.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/rich-dark.png` });
    await chart.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/rich-dark-chart.png` });

    // full screen and back (Esc)
    await flow.getByRole("button", { name: "全螢幕" }).click();
    await expect(flow).toHaveClass(/full/);
    await page.screenshot({ path: `${SCREENS}/rich-flow-full.png` });
    await page.keyboard.press("Escape");
    await expect(flow).not.toHaveClass(/full/);

    await page.setViewportSize({ width: 390, height: 844 });
    await page.emulateMedia({ colorScheme: "light" });
    await mind.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/rich-phone.png` });
    await flow.scrollIntoViewIfNeeded();
    await expect(flow.locator(".react-flow__minimap")).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/rich-phone-flow.png` });
    await page.setViewportSize({ width: 1100, height: 1500 });

    await reply.getByText("外部圖片 · pics.example.test").click();
    await expect(reply.locator("img.md-img")).toHaveAttribute(
      "src",
      "https://pics.example.test/a.png",
    );
    await expect.poll(() => requests.length).toBeGreaterThan(0);
  } finally {
    await svc.stop();
  }
});

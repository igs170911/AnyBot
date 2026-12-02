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
    await expect(reply.locator(".md-mermaid-svg svg")).toHaveCount(2, {
      timeout: 15_000,
    });
    await expect(reply.locator(".md-mermaid-svg svg").nth(1)).toBeVisible({
      timeout: 20_000,
    });

    // an external image is a card: no request until it is clicked
    await expect(reply.getByText("外部圖片 · pics.example.test")).toBeVisible();
    expect(requests).toEqual([]);
    await page.screenshot({ path: `${SCREENS}/rich.png`, fullPage: true });

    await page.emulateMedia({ colorScheme: "dark" });
    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(reply.locator(".md-mermaid-svg svg").first()).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/rich-dark.png`, fullPage: true });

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

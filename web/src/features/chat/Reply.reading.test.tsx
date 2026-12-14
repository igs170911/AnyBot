import { cleanup, render } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, expect, it } from "vitest";
import { botItem } from "../../lib/chatKit.testutil";
import { Reply } from "./Reply";

afterEach(cleanup);

function answer(text: string, running = false) {
  const item = botItem(1, text, { status: running ? "running" : "done" });
  return <Reply item={item} shown={item} all={1} at={0} pick={() => {}} />;
}

it("breaks up a wall of text at sentence boundaries without losing or reordering words", () => {
  const view = render(answer(""));
  fc.assert(
    fc.property(
      fc.array(
        fc.constantFrom(
          "選擇車牌類別。",
          "再查詢管轄區域！",
          "日期是 12/15 嗎？",
          "已確認車牌 🚗。",
        ),
        { minLength: 30, maxLength: 75 },
      ),
      fc.boolean(),
      (sentences, running) => {
        const text = sentences.join("");
        view.rerender(answer(text, running));
        const paragraphs = [
          ...view.container.querySelectorAll(".text .md > p"),
        ].map((p) => p.textContent);
        expect(paragraphs.length).toBeGreaterThan(1);
        expect(paragraphs.join("")).toBe(text);
        for (const p of paragraphs) expect(p).toMatch(/[。！？]$/u);
      },
    ),
    { numRuns: 30 },
  );
});

it("keeps links, inline code, lists and fenced code intact", () => {
  const sentence = "先確認車種，再核對日期。";
  const long = sentence.repeat(18);
  const { container } = render(
    answer(
      `${long}**結論**[公告](https://example.org) \`a.b\`。\n\n- ${long}\n\n\`\`\`txt\n${long}\n\`\`\``,
    ),
  );
  expect(container.querySelectorAll(".text .md > p").length).toBeGreaterThan(1);
  expect(container.querySelector("strong")?.textContent).toBe("結論");
  expect(container.querySelector("a")?.textContent).toBe("公告");
  expect(container.querySelector("p code")?.textContent).toBe("a.b");
  expect(container.querySelector("li")?.textContent).toBe(long);
  expect(container.querySelector("pre")?.textContent?.trim()).toBe(long);
});

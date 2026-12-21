import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { cleanForSpeech, SentenceBuffer } from "./sentenceBuffer";

describe("cleanForSpeech", () => {
  it("removes markdown formatting, code fences, and raw URLs", () => {
    expect(
      cleanForSpeech(
        "## 結論\n**你好**，請看 [官方網站](https://example.com) 與 `code`",
      ),
    ).toBe("結論 你好，請看 官方網站 與 code");
    expect(
      cleanForSpeech("說明如下：\n```ts\nconst x = 1;\n```\n完成了。"),
    ).toBe("說明如下： 完成了。");
  });
});

describe("SentenceBuffer", () => {
  it("splits Chinese and English sentences incrementally as deltas arrive", () => {
    const buf = new SentenceBuffer();
    expect(buf.push("你好")).toEqual([]);
    expect(buf.push("，今天天氣不錯。明天")).toEqual(["你好，今天天氣不錯。"]);
    expect(buf.push("應該也不錯！Hello world. Next")).toEqual([
      "明天應該也不錯！",
      "Hello world.",
    ]);
    expect(buf.flush()).toEqual(["Next"]);
  });

  it("does not split decimal numbers or read fenced code blocks aloud", () => {
    const buf = new SentenceBuffer();
    expect(
      buf.push("版本是 3.14 版，請看：\n```python\nprint(1)\n```\n沒問題。"),
    ).toEqual(["版本是 3.14 版，請看：", "沒問題。"]);
    expect(buf.flush()).toEqual([]);
  });

  it("produces the same spoken sentences regardless of how deltas are chunked", () => {
    fc.assert(
      fc.property(
        fc.array(
          fc.constantFrom(
            "你好。",
            "沒問題！",
            "測試一下？",
            "今天很順利\n",
            "Hello there. ",
          ),
          { minLength: 1, maxLength: 8 },
        ),
        fc.integer({ min: 1, max: 5 }),
        (parts, step) => {
          const full = parts.join("");
          const whole = new SentenceBuffer();
          const expected = [...whole.push(full), ...whole.flush()];

          const chunked = new SentenceBuffer();
          const actual: string[] = [];
          for (let i = 0; i < full.length; i += step) {
            actual.push(...chunked.push(full.slice(i, i + step)));
          }
          actual.push(...chunked.flush());
          expect(actual).toEqual(expected);
        },
      ),
    );
  });
});

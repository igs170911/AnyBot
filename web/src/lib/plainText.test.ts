import { describe, expect, it } from "vitest";
import { plainLines, plainText } from "./plainText";

describe("plainText", () => {
  // FR-chat-29
  it("strips_markdown_marks", () => {
    expect(plainText("## 標題\n\n- **粗** 和 *斜* 與 `code`\n> 引用")).toBe(
      "標題 粗 和 斜 與 code 引用",
    );
  });
  it("keeps_link_text_and_names_images_and_code", () => {
    expect(plainText("看[文件](https://a.b/c)和![圖](/x.png)")).toBe(
      "看文件和圖片",
    );
    expect(plainText("前\n```py\nprint(1)\n```\n後")).toBe("前 程式碼 後");
    expect(plainText("前\n```py\nprint(")).toBe("前 程式碼");
  });
  it("collapses_whitespace_and_table_rules", () => {
    expect(plainText("| a | b |\n|---|---|\n| 1 | 2 |")).toBe("a b 1 2");
  });
});

describe("plainLines", () => {
  it("keeps_lines_and_code", () => {
    expect(plainLines("## 標題\n\n- **粗**\n\n```py\nprint(1)\n```\n後")).toBe(
      "標題\n\n粗\n\nprint(1)\n\n後",
    );
  });
});

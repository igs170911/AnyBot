import { describe, expect, it } from "vitest";
import { mindmapLabel, mindmapToOutline } from "./mindmapOutline";

describe("mindmapToOutline", () => {
  it("turns_indent_into_nested_items_under_a_root_heading", () => {
    const code = `mindmap
  root((學習計畫))
    基礎
      語法
      ::icon(fa fa-book)
      工具
    進階
      專案
`;
    expect(mindmapToOutline(code)).toBe(
      "# 學習計畫\n\n- 基礎\n  - 語法\n  - 工具\n- 進階\n  - 專案",
    );
  });

  it("drops_ids_shapes_quotes_and_classes", () => {
    expect(mindmapLabel("id[方形]")).toBe("方形");
    expect(mindmapLabel("id(圓角)")).toBe("圓角");
    expect(mindmapLabel("id))爆炸((")).toBe("爆炸");
    expect(mindmapLabel("id)雲(")).toBe("雲");
    expect(mindmapLabel("id{{六角}}")).toBe("六角");
    expect(mindmapLabel('a["引號"]')).toBe("引號");
    expect(mindmapLabel("a[`**粗**`]")).toBe("**粗**");
    expect(mindmapLabel("純文字 :::urgent")).toBe("純文字");
    expect(mindmapLabel("一<br/>二")).toBe("一 二");
  });

  it("keeps_siblings_of_a_deeper_branch_at_their_own_level", () => {
    const code = "mindmap\nroot\n  a\n      a1\n  b";
    expect(mindmapToOutline(code)).toBe("# root\n\n- a\n  - a1\n- b");
  });
});

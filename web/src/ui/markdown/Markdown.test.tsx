import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadLanguage } from "./highlight";
import { Linkify } from "./Linkify";
import { hasOpenFence, Markdown } from "./Markdown";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const lines = (n: number) =>
  Array.from({ length: n }, (_, i) => `line${i + 1}`).join("\n");

describe("blocks", () => {
  // FR-chat-23
  it("renders_headings_lists_quotes_and_emphasis", () => {
    const { container } = render(
      <Markdown
        text={
          "# 大標\n\n## 中標\n\n- 甲\n- 乙\n\n1. 一\n2. 二\n\n- [x] 完成\n- [ ] 待辦\n\n> 引用\n\n**粗** *斜* ~~刪~~"
        }
      />,
    );
    expect(container.querySelector("h1")?.textContent).toBe("大標");
    expect(container.querySelector("h2")?.textContent).toBe("中標");
    expect(container.querySelectorAll("ul").length).toBe(2);
    expect(container.querySelectorAll("ol li").length).toBe(2);
    const boxes = container.querySelectorAll('input[type="checkbox"]');
    expect(boxes.length).toBe(2);
    expect((boxes[0] as HTMLInputElement).checked).toBe(true);
    expect(container.querySelector("blockquote")?.textContent).toContain(
      "引用",
    );
    expect(container.querySelector("strong")?.textContent).toBe("粗");
    expect(container.querySelector("em")?.textContent).toBe("斜");
    expect(container.querySelector("del")?.textContent).toBe("刪");
  });
});

describe("safety", () => {
  // FR-chat-30, NFR-chat-12
  it("never_runs_html_or_script_links", () => {
    const { container } = render(
      <Markdown
        text={
          '<script>window.__x=1</script>\n\n<img src="x" onerror="window.__x=2">\n\n[點](javascript:alert(1)) [資](data:text/html,hi) [好](https://example.com/a)'
        }
      />,
    );
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("[onerror]")).toBeNull();
    const links = container.querySelectorAll("a");
    expect(links.length).toBe(1);
    expect(links[0]?.getAttribute("href")).toBe("https://example.com/a");
    expect(container.textContent).toContain("點");
    expect(container.textContent).toContain("資");
  });
});

describe("links", () => {
  it("opens_in_new_tab_and_shows_domain", () => {
    const { container } = render(
      <Markdown text="[文件](https://docs.example.org/x)" />,
    );
    const a = container.querySelector("a");
    expect(a?.getAttribute("target")).toBe("_blank");
    expect(a?.getAttribute("rel")).toBe("noopener noreferrer");
    expect(container.querySelector(".md-host")?.textContent).toBe(
      "docs.example.org",
    );
  });

  // #671: the Bot sends people to a settings page of this app
  it("opens_an_app_page_in_place", () => {
    const { container } = render(
      <Markdown text="[管理 › 安全](#/manage/security)" />,
    );
    const a = container.querySelector("a");
    expect(a?.getAttribute("href")).toBe("#/manage/security");
    expect(a?.getAttribute("target")).toBeNull();
    expect(container.querySelector(".md-host")).toBeNull();
  });

  // FR-chat-29
  it("linkifies_plain_user_text", () => {
    const { container } = render(<Linkify text="看 https://a.example/x 吧" />);
    expect(container.querySelector("a")?.getAttribute("href")).toBe(
      "https://a.example/x",
    );
    expect(container.textContent).toBe("看 https://a.example/x 吧");
  });
});

describe("code", () => {
  // FR-chat-24
  it("shows_language_colours_and_copies", async () => {
    const write = vi.fn(() => Promise.resolve());
    Object.assign(navigator, { clipboard: { writeText: write } });
    vi.stubGlobal("isSecureContext", true);
    const { container } = render(
      <Markdown text={"```python\ndef f():\n    return 1\n```"} />,
    );
    expect(container.querySelector(".md-code-lang")?.textContent).toBe(
      "python",
    );
    await waitFor(() =>
      expect(container.querySelector(".hljs-keyword")?.textContent).toBe("def"),
    );
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "複製" }));
    });
    expect(write).toHaveBeenCalledWith("def f():\n    return 1");
    expect(screen.getByText("已複製")).toBeTruthy();
  });

  // FR-chat-24
  it("collapses_blocks_over_20_lines", () => {
    const { container, rerender } = render(
      <Markdown text={`\`\`\`\n${lines(21)}\n\`\`\``} />,
    );
    expect(container.querySelector(".md-code.collapsed")).not.toBeNull();
    fireEvent.click(screen.getByText("展開（共 21 行）"));
    expect(container.querySelector(".md-code.collapsed")).toBeNull();
    rerender(<Markdown text={`\`\`\`\n${lines(20)}\n\`\`\``} />);
    expect(screen.queryByText(/展開/)).toBeNull();
  });
});

describe("streaming", () => {
  // FR-chat-23
  it("draws_an_unclosed_fence_as_code_and_colours_when_settled", async () => {
    await loadLanguage("js");
    vi.useFakeTimers();
    try {
      const text = "先說\n\n```js\nconst a = 1;";
      expect(hasOpenFence(text)).toBe(true);
      expect(hasOpenFence(`${text}\n\`\`\``)).toBe(false);
      const { container } = render(<Markdown text={text} streaming />);
      expect(container.querySelector(".md-code pre")).not.toBeNull();
      expect(container.querySelector(".hljs-keyword")).toBeNull();
      act(() => {
        vi.advanceTimersByTime(160);
      });
      expect(container.querySelector(".hljs-keyword")?.textContent).toBe(
        "const",
      );
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("tables", () => {
  const md =
    "| 名稱 | 數量 | 價格 |\n|---|---|---|\n| 蘋果 | 3 | 12.5 |\n| 梨 | 10 | 1,200 |";
  // FR-chat-25
  it("wraps_scrolls_right_aligns_numbers_and_copies_tsv", async () => {
    const write = vi.fn(() => Promise.resolve());
    Object.assign(navigator, { clipboard: { writeText: write } });
    vi.stubGlobal("isSecureContext", true);
    const { container } = render(<Markdown text={md} />);
    expect(container.querySelector(".md-table-scroll table")).not.toBeNull();
    const cells = container.querySelectorAll<HTMLElement>("td");
    expect(cells[0]?.dataset.num).toBe("");
    expect(cells[1]?.dataset.num).toBe("1");
    expect(cells[2]?.dataset.num).toBe("1");
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "複製" }));
    });
    expect(write).toHaveBeenCalledWith(
      "名稱\t數量\t價格\n蘋果\t3\t12.5\n梨\t10\t1,200",
    );
  });
});

it("makes a plain answer checklist usable immediately and keeps independent items", () => {
  const { rerender } = render(<Markdown text={"- [ ] Review\n- [x] Send"} />);
  const review = screen.getByRole("checkbox", {
    name: "Review",
  }) as HTMLInputElement;
  fireEvent.click(review);
  expect(review.checked).toBe(true);
  expect(
    (screen.getByRole("checkbox", { name: "Send" }) as HTMLInputElement)
      .checked,
  ).toBe(true);
  rerender(<Markdown text={"- [ ] Archive"} />);
  expect(
    (screen.getByRole("checkbox", { name: "Archive" }) as HTMLInputElement)
      .checked,
  ).toBe(false);
});

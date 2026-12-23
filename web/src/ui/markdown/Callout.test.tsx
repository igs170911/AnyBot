import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Markdown } from "./Markdown";

afterEach(cleanup);

describe("rich replies", () => {
  // FR-chat-34
  it("draws a callout for each kind and keeps the body", () => {
    const { container } = render(
      <Markdown text={"> [!TIP]\n> 先做**原型**\n\n> [!WARNING]\n> 小心"} />,
    );
    expect(container.querySelector(".markdown-alert-tip")).not.toBeNull();
    expect(container.querySelector(".markdown-alert-warning")).not.toBeNull();
    expect(
      container.querySelector(".markdown-alert-tip strong")?.textContent,
    ).toBe("原型");
    // Lucide icons, not the plugin's octicons
    expect(container.querySelector(".octicon")).toBeNull();
    expect(container.querySelectorAll(".alert-icon")).toHaveLength(2);
  });
  it("leaves a callout marker inside a code fence as code", () => {
    const { container } = render(
      <Markdown text={"```\n> [!NOTE]\n> x\n```"} />,
    );
    expect(container.querySelector(".markdown-alert")).toBeNull();
    expect(container.textContent).toContain("[!NOTE]");
  });
  // FR-chat-30, NFR-chat-12
  it("never runs raw html, in a callout either", () => {
    const { container } = render(
      <Markdown
        text={"> [!NOTE]\n> <script>alert(1)</script> <details>x</details>"}
      />,
    );
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("details")).toBeNull();
  });
  it("renders footnotes", () => {
    const { container } = render(<Markdown text={"字[^1]\n\n[^1]: 註解"} />);
    expect(container.querySelector("section.footnotes")).not.toBeNull();
  });
  it("captions an image with its alt text", () => {
    const { container } = render(<Markdown text="![示意圖](/api/x.png)" />);
    expect(container.querySelector(".md-cap")?.textContent).toBe("示意圖");
  });
  // FR-chat-34
  it("sorts a table by a column and back, without touching the text", () => {
    const text = "|名|數|\n|-|-|\n|甲|10|\n|乙|9|\n|丙|100|";
    const { container } = render(<Markdown text={text} />);
    const order = () =>
      Array.from(container.querySelectorAll("tbody tr")).map(
        (r) => (r as HTMLTableRowElement).cells[0]?.textContent,
      );
    const th = container.querySelectorAll("th .md-sort")[1] as HTMLElement;
    expect(order()).toEqual(["甲", "乙", "丙"]);
    fireEvent.click(th);
    expect(order()).toEqual(["乙", "甲", "丙"]);
    fireEvent.click(th);
    expect(order()).toEqual(["丙", "甲", "乙"]);
    fireEvent.click(th);
    expect(order()).toEqual(["甲", "乙", "丙"]);
    expect(container.querySelector(".md-table-title")?.textContent).toContain(
      "3 列",
    );
  });
});

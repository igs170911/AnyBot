import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Pin, Trash2 } from "lucide-react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MENU, MenuItem, MenuNote, MenuSep, MenuSub } from "./Menu";

afterEach(cleanup);

describe("Menu", () => {
  it("a line has its icon and words and runs on click", () => {
    const run = vi.fn();
    render(
      <div className={MENU} role="menu">
        <MenuItem icon={Pin} label="釘選" onSelect={run} />
      </div>,
    );
    const line = screen.getByRole("menuitem", { name: "釘選" });
    expect(line.querySelector("svg.ui-menu-icon")).not.toBeNull();
    fireEvent.click(line);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("danger is red-classed, disabled does not run, and a link is an anchor", () => {
    const run = vi.fn();
    render(
      <div role="menu">
        <MenuItem icon={Trash2} label="刪除" danger onSelect={run} />
        <MenuItem icon={Pin} label="關著" disabled onSelect={run} />
        <MenuItem icon={Pin} label="去" href="#/x" />
      </div>,
    );
    expect(screen.getByRole("menuitem", { name: "刪除" }).classList).toContain(
      "danger",
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "關著" }));
    expect(run).not.toHaveBeenCalled();
    const link = screen.getByRole("menuitem", { name: "去" });
    expect(link.tagName).toBe("A");
    expect(link.getAttribute("href")).toBe("#/x");
  });

  it("a submenu line has an arrow and says whether it is open", () => {
    const { rerender } = render(
      <MenuItem icon={Pin} label="移至" sub={{ open: false }} />,
    );
    const line = screen.getByRole("menuitem", { name: "移至" });
    expect(line.getAttribute("aria-haspopup")).toBe("menu");
    expect(line.getAttribute("aria-expanded")).toBe("false");
    expect(line.querySelector(".ui-menu-arrow")).not.toBeNull();
    rerender(<MenuItem icon={Pin} label="移至" sub={{ open: true }} />);
    expect(line.getAttribute("aria-expanded")).toBe("true");
    expect(line.classList).toContain("open");
  });

  it("separators, nested lists, end words and notes", () => {
    render(
      <div role="menu">
        <MenuItem icon={Pin} label="通知" end="已開啟" />
        <MenuSep />
        <MenuSub label="分區">
          <MenuItem icon={Pin} label="工作" />
        </MenuSub>
        <MenuNote className="msg-info">m · 7 token</MenuNote>
      </div>,
    );
    expect(screen.getByText("已開啟").className).toBe("ui-menu-end");
    expect(screen.getByRole("separator")).toBeTruthy();
    expect(screen.getByRole("menu", { name: "分區" })).toBeTruthy();
    expect(screen.getByText("m · 7 token").className).toBe(
      "ui-menu-note msg-info",
    );
  });
});

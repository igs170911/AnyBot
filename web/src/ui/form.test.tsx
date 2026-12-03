import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Copy, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FilterBar } from "./FilterBar";
import { IconButton } from "./IconButton";
import { RowActions } from "./RowActions";
import { SearchField } from "./SearchField";
import { Select } from "./Select";
import { TextArea } from "./TextArea";
import { TextField } from "./TextField";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const OPTIONS = [
  { value: "a", label: "Apple" },
  { value: "b", label: "Banana" },
  { value: "c", label: "Cherry" },
];

function Harness({ onChange }: { onChange?: (v: string) => void }) {
  const [v, setV] = useState("a");
  return (
    <Select
      label="水果"
      value={v}
      options={OPTIONS}
      onChange={(n) => {
        setV(n);
        onChange?.(n);
      }}
    />
  );
}

describe("Select", () => {
  it("shows_the_current_label_and_opens_a_listbox_with_the_current_selected", () => {
    render(<Harness />);
    const btn = screen.getByRole("button", { name: "水果" });
    expect(btn.textContent).toBe("Apple");
    expect(screen.queryByRole("listbox")).toBeNull();
    fireEvent.click(btn);
    expect(screen.getByRole("listbox")).toBeTruthy();
    expect(
      screen
        .getByRole("option", { name: "Apple" })
        .getAttribute("aria-selected"),
    ).toBe("true");
  });
  it("click_picks_and_closes", () => {
    const f = vi.fn();
    render(<Harness onChange={f} />);
    fireEvent.click(screen.getByRole("button", { name: "水果" }));
    fireEvent.click(screen.getByRole("option", { name: "Cherry" }));
    expect(f).toHaveBeenCalledWith("c");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(screen.getByRole("button", { name: "水果" }).textContent).toBe(
      "Cherry",
    );
  });
  it("arrow_keys_and_enter_pick", () => {
    const f = vi.fn();
    render(<Harness onChange={f} />);
    fireEvent.click(screen.getByRole("button", { name: "水果" }));
    const list = screen.getByRole("listbox");
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "ArrowUp" });
    fireEvent.keyDown(list, { key: "Enter" });
    expect(f).toHaveBeenCalledWith("b");
  });
  it("typing_jumps_to_a_matching_option_and_escape_closes_without_picking", () => {
    const f = vi.fn();
    render(<Harness onChange={f} />);
    fireEvent.click(screen.getByRole("button", { name: "水果" }));
    const list = screen.getByRole("listbox");
    fireEvent.keyDown(list, { key: "c" });
    fireEvent.keyDown(list, { key: "Enter" });
    expect(f).toHaveBeenCalledWith("c");
    fireEvent.click(screen.getByRole("button", { name: "水果" }));
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(f).toHaveBeenCalledTimes(1);
  });
  it("a_press_outside_closes_it", () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "水果" }));
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("listbox")).toBeNull();
  });
});

describe("text inputs", () => {
  it("search_clears_and_reports_changes", () => {
    const f = vi.fn();
    const { rerender } = render(
      <SearchField label="搜尋" value="" onChange={f} />,
    );
    expect(screen.queryByRole("button", { name: "清除" })).toBeNull();
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "x" } });
    expect(f).toHaveBeenCalledWith("x");
    rerender(<SearchField label="搜尋" value="x" onChange={f} />);
    fireEvent.click(screen.getByRole("button", { name: "清除" }));
    expect(f).toHaveBeenLastCalledWith("");
  });
  it("text_field_and_area_show_the_error_under_the_box", () => {
    render(
      <>
        <TextField aria-label="一" error="不行" />
        <TextArea aria-label="二" error="也不行" />
        <TextField aria-label="三" />
      </>,
    );
    const one = screen.getByLabelText("一");
    expect(one.getAttribute("aria-invalid")).toBe("true");
    expect(
      document.getElementById(one.getAttribute("aria-describedby") ?? "")
        ?.textContent,
    ).toBe("不行");
    expect(screen.getByLabelText("二").className).toContain("ui-area");
    expect(screen.getByText("也不行")).toBeTruthy();
    expect(screen.getByLabelText("三").getAttribute("aria-invalid")).toBeNull();
  });
  it("icon_button_label_is_name_and_tooltip", () => {
    const f = vi.fn();
    render(<IconButton icon={Copy} label="複製" onClick={f} />);
    const b = screen.getByRole("button", { name: "複製" });
    expect(b.getAttribute("title")).toBe("複製");
    fireEvent.click(b);
    expect(f).toHaveBeenCalled();
  });
});

describe("RowActions", () => {
  it("no_items_means_no_menu_button", () => {
    render(
      <RowActions
        primary={{ icon: Pencil, label: "修改", onClick: () => {} }}
      />,
    );
    expect(screen.getByRole("button", { name: "修改" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "更多" })).toBeNull();
  });
  it("menu_puts_delete_last_after_a_rule_and_runs_then_closes", () => {
    const del = vi.fn();
    const copy = vi.fn();
    const { container } = render(
      <RowActions
        toggle={<i>tg</i>}
        items={[
          { icon: Trash2, label: "刪除", onSelect: del, danger: true },
          { icon: Copy, label: "複製", onSelect: copy },
        ]}
      />,
    );
    expect(screen.getByText("tg")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    const lines = screen.getAllByRole("menuitem").map((l) => l.textContent);
    expect(lines).toEqual(["複製", "刪除"]);
    expect(container.querySelector(".ui-menu-sep")).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: "刪除" }).className).toContain(
      "danger",
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "複製" }));
    expect(copy).toHaveBeenCalled();
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "刪除" }));
    expect(del).toHaveBeenCalled();
  });
  it("escape_and_outside_press_close_the_menu", () => {
    render(
      <RowActions
        items={[{ icon: Copy, label: "複製", onSelect: () => {} }]}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("FilterBar", () => {
  const media = (matches: boolean) =>
    vi.stubGlobal("matchMedia", () => ({
      matches,
      addEventListener: () => {},
      removeEventListener: () => {},
    }));
  it("desktop_shows_selects_search_and_tools_in_one_row", () => {
    media(false);
    render(
      <FilterBar
        selects={<i>sel</i>}
        search={<b>find</b>}
        tools={<u>tool</u>}
      />,
    );
    expect(screen.getByText("sel")).toBeTruthy();
    expect(screen.getByText("find")).toBeTruthy();
    expect(screen.getByText("tool")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "篩選" })).toBeNull();
  });
  it("phone_folds_the_selects_behind_a_filter_button", () => {
    media(true);
    render(<FilterBar selects={<i>sel</i>} search={<b>find</b>} />);
    expect(screen.queryByText("sel")).toBeNull();
    const b = screen.getByRole("button", { name: "篩選" });
    fireEvent.click(b);
    expect(screen.getByText("sel")).toBeTruthy();
    fireEvent.click(b);
    expect(screen.queryByText("sel")).toBeNull();
  });
});

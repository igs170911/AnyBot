import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Bot, Inbox } from "lucide-react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Dialog } from "./Dialog";
import { Disclosure } from "./Disclosure";
import { EmptyState } from "./EmptyState";
import { ErrorNote } from "./ErrorNote";
import { FieldRow } from "./FieldRow";
import { ListRow } from "./ListRow";
import { RowButton } from "./RowButton";
import { Section } from "./Section";
import { Skeleton } from "./Skeleton";
import { Tag } from "./Tag";
import { TileCard } from "./TileCard";

afterEach(cleanup);

describe("Section and FieldRow", () => {
  it("section_shows_title_hint_action_and_content", () => {
    render(
      <Section title="T" hint="H" action={<b>act</b>}>
        body
      </Section>,
    );
    expect(screen.getByRole("heading", { name: "T" })).toBeTruthy();
    expect(screen.getByText("H")).toBeTruthy();
    expect(screen.getByText("act")).toBeTruthy();
    expect(screen.getByText("body")).toBeTruthy();
  });
  it("field_row_mode_is_a_class_and_own_gets_a_dot", () => {
    const { container } = render(
      <>
        <FieldRow label="a" mode="inherit">
          x
        </FieldRow>
        <FieldRow label="b" mode="own">
          y
        </FieldRow>
        <FieldRow label="c">z</FieldRow>
      </>,
    );
    const rows = container.querySelectorAll(".ui-field-row");
    expect(rows[0]?.className).toContain("inherit");
    expect(rows[1]?.className).toContain("own");
    expect(rows[1]?.querySelector("i")).toBeTruthy();
    expect(rows[2]?.className).toContain("plain");
    expect(rows[2]?.querySelector("i")).toBeNull();
  });
});

describe("ListRow and TileCard", () => {
  it("meta_is_joined_with_dots_and_blanks_dropped", () => {
    const { container } = render(
      <ListRow
        icon={Bot}
        title="名"
        meta={["a", undefined, false, "b"]}
        time="now"
        href="#/x"
      />,
    );
    expect(container.querySelector(".ui-list-meta")?.textContent).toBe("a · b");
    expect(screen.getByRole("link").getAttribute("href")).toBe("#/x");
    expect(screen.getByText("now")).toBeTruthy();
  });
  it("lead_replaces_the_icon_and_no_meta_means_no_meta_line", () => {
    const { container } = render(
      <ListRow lead={<i>face</i>} title="t" icon={Bot} />,
    );
    expect(container.querySelector(".ui-list-lead")).toBeTruthy();
    expect(container.querySelector(".ui-list-icon")).toBeNull();
    expect(container.querySelector(".ui-list-meta")).toBeNull();
  });
  it("tile_is_a_link_or_a_button", () => {
    const f = vi.fn();
    render(
      <>
        <TileCard name="L" href="#/a">
          p
        </TileCard>
        <TileCard name="B" onClick={f}>
          q
        </TileCard>
      </>,
    );
    expect(screen.getByRole("link", { name: /L/ })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /B/ }));
    expect(f).toHaveBeenCalled();
  });
});

describe("picked tile and toggling row", () => {
  it("a_selected_tile_says_so_and_a_toggle_row_text_is_a_button", () => {
    const f = vi.fn();
    render(
      <>
        <TileCard name="B" selected onClick={() => undefined}>
          q
        </TileCard>
        <ListRow title="row" expanded onToggle={f} />
        <Section title="S" label="named">
          x
        </Section>
      </>,
    );
    expect(
      screen.getByRole("button", { name: /B/ }).getAttribute("aria-pressed"),
    ).toBe("true");
    const row = screen.getByRole("button", { name: /row/ });
    expect(row.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(row);
    expect(f).toHaveBeenCalled();
    expect(screen.getByRole("region", { name: "named" })).toBeTruthy();
  });
});

describe("Disclosure, Tag, states", () => {
  it("disclosure_opens_and_closes_on_click", () => {
    render(<Disclosure title="進階">內容</Disclosure>);
    const b = screen.getByRole("button", { name: "進階" });
    expect(b.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("內容")).toBeNull();
    fireEvent.click(b);
    expect(b.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("內容")).toBeTruthy();
    fireEvent.click(b);
    expect(screen.queryByText("內容")).toBeNull();
  });
  it("disclosure_can_start_open", () => {
    render(
      <Disclosure title="x" defaultOpen>
        in
      </Disclosure>,
    );
    expect(screen.getByText("in")).toBeTruthy();
  });
  it("tag_wears_the_tag_class", () => {
    const { container } = render(<Tag>指令密鑰</Tag>);
    expect(container.querySelector(".tag")?.textContent).toBe("指令密鑰");
  });
  it("empty_state_has_text_and_optional_action", () => {
    render(<EmptyState icon={Inbox} text="空" action={<b>go</b>} />);
    expect(screen.getByText("空")).toBeTruthy();
    expect(screen.getByText("go")).toBeTruthy();
  });
  it("skeleton_has_one_bar_per_row_and_a_status_role", () => {
    const { container } = render(<Skeleton rows={4} />);
    expect(container.querySelectorAll("i").length).toBe(4);
    expect(screen.getByRole("status")).toBeTruthy();
  });
  it("error_note_retries_only_when_it_can", () => {
    const f = vi.fn();
    const { rerender } = render(<ErrorNote text="壞了" retry={f} />);
    expect(screen.getByRole("alert").textContent).toContain("壞了");
    fireEvent.click(screen.getByRole("button"));
    expect(f).toHaveBeenCalled();
    rerender(<ErrorNote text="壞了" />);
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("Dialog", () => {
  it("cancel_confirm_and_escape", () => {
    const close = vi.fn();
    const ok = vi.fn();
    render(
      <Dialog
        title="刪除？"
        onClose={close}
        confirm={{ label: "刪除", variant: "danger", onClick: ok }}
      >
        內文
      </Dialog>,
    );
    expect(screen.getByRole("dialog", { name: "刪除？" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "刪除" }).className).toContain(
      "danger",
    );
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(ok).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(close).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(close).toHaveBeenCalledTimes(2);
  });
  it("label_names_the_dialog_and_confirm_defaults_to_primary_and_can_be_disabled", () => {
    render(
      <Dialog
        title="長標題"
        label="短名"
        onClose={() => undefined}
        confirm={{ label: "好", onClick: () => undefined, disabled: true }}
      />,
    );
    expect(screen.getByRole("dialog", { name: "短名" })).toBeTruthy();
    const b = screen.getByRole("button", { name: "好" });
    expect(b.className).toContain("primary");
    expect((b as HTMLButtonElement).disabled).toBe(true);
  });
  it("focus_moves_inside_when_it_opens", () => {
    render(
      <Dialog
        title="t"
        onClose={() => undefined}
        confirm={{ label: "好", onClick: () => undefined }}
      />,
    );
    expect(screen.getByRole("dialog").contains(document.activeElement)).toBe(
      true,
    );
  });
});

describe("RowButton", () => {
  it("is_a_plain_button_that_keeps_the_callers_class", () => {
    const click = vi.fn();
    render(
      <RowButton className="mine" onClick={click}>
        row
      </RowButton>,
    );
    const b = screen.getByRole("button", { name: "row" });
    expect(b.getAttribute("type")).toBe("button");
    expect(b.className).toBe("row-btn mine");
    fireEvent.click(b);
    expect(click).toHaveBeenCalled();
  });
});

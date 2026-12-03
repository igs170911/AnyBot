import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Button } from "./Button";
import { DesignSheet } from "./DesignSheet";
import { Page } from "./Page";
import { StatusPill } from "./StatusPill";
import { Toggle } from "./Toggle";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Button", () => {
  it("variant_and_size_become_classes_and_type_defaults_to_button", () => {
    render(
      <Button variant="danger" size="sm" className="x">
        go
      </Button>,
    );
    const b = screen.getByRole("button", { name: "go" });
    expect(b.className).toBe("btn danger sm x");
    expect(b.getAttribute("type")).toBe("button");
    cleanup();
    render(<Button>plain</Button>);
    expect(screen.getByRole("button").className).toBe("btn");
  });
  it("click_and_disabled_work", () => {
    const f = vi.fn();
    render(
      <Button onClick={f} disabled>
        no
      </Button>,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(f).not.toHaveBeenCalled();
  });
});

describe("Toggle", () => {
  it("shows_state_and_asks_for_the_opposite", () => {
    const f = vi.fn();
    render(<Toggle label="L" on={true} onChange={f} />);
    const sw = screen.getByRole("switch", { name: "L" });
    expect(sw.getAttribute("aria-checked")).toBe("true");
    expect(sw.className).toContain("on");
    fireEvent.click(sw);
    expect(f).toHaveBeenCalledWith(false);
  });
});

describe("StatusPill and Page", () => {
  it("pill_class_follows_status", () => {
    const { container } = render(<StatusPill status="wait">等</StatusPill>);
    expect(container.querySelector(".st-pill-wait")?.textContent).toBe("等");
  });
  it("page_has_title_actions_and_content", () => {
    render(
      <Page title="任務" actions={<button type="button">act</button>}>
        內容
      </Page>,
    );
    expect(screen.getByRole("heading", { name: "任務" })).toBeTruthy();
    expect(screen.getByText("act")).toBeTruthy();
    expect(screen.getByText("內容")).toBeTruthy();
  });
});

describe("Page kinds", () => {
  it("kind_picks_the_column_and_back_and_tabs_render", () => {
    const { container } = render(
      <Page
        kind="settings"
        title="T"
        back={{ label: "上層", href: "#/up" }}
        tabs={<i>tabs</i>}
        actions={<b>act</b>}
      >
        x
      </Page>,
    );
    expect(container.querySelector(".pg.pg-settings")).toBeTruthy();
    expect(
      screen.getByRole("link", { name: "上層" }).getAttribute("href"),
    ).toBe("#/up");
    const head = container.querySelector(".pg-head");
    expect(head?.textContent).toBe("Ttabsact");
  });
  it("no_title_no_head_and_full_has_its_class", () => {
    const { container } = render(<Page kind="full">x</Page>);
    expect(container.querySelector(".pg-head")).toBeNull();
    expect(container.querySelector(".pg.pg-full")).toBeTruthy();
  });
});

describe("DesignSheet", () => {
  it("shows_the_tokens_and_shared_components", () => {
    vi.stubGlobal("matchMedia", () => ({
      matches: false,
      addEventListener: () => {},
      removeEventListener: () => {},
    }));
    const { container } = render(<DesignSheet />);
    expect(screen.getAllByRole("heading", { level: 1 }).length).toBeGreaterThan(
      0,
    );
    expect(
      container.querySelectorAll(".ds-card").length,
    ).toBeGreaterThanOrEqual(3);
    expect(container.querySelector(".st-pill")).toBeTruthy();
    expect(container.querySelector(".toast")).toBeTruthy();
  });
});

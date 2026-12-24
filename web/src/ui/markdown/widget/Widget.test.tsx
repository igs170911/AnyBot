import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Markdown } from "../Markdown";
import { Widget } from "./Widget";
import { WidgetActions } from "./WidgetActions";

afterEach(cleanup);

function post(source: unknown, data: unknown) {
  act(() => {
    window.dispatchEvent(
      new MessageEvent("message", { data, source: source as Window }),
    );
  });
}

function setup(send = vi.fn()) {
  const view = render(
    <WidgetActions.Provider value={{ send }}>
      <Widget code="<b>hi</b>" />
    </WidgetActions.Provider>,
  );
  const frame = view.container.querySelector("iframe") as HTMLIFrameElement;
  return { frame, win: frame.contentWindow, send };
}

describe("Widget", () => {
  it("runs_in_a_sandbox_with_csp_and_theme_variables", () => {
    document.documentElement.style.setProperty("--ink", "#123456");
    const { frame } = setup();
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts");
    const doc = frame.getAttribute("srcdoc") ?? "";
    expect(doc).toContain("default-src 'none'");
    expect(doc).toContain("--ink:#123456");
    expect(doc).toContain("<b>hi</b>");
    document.documentElement.style.removeProperty("--ink");
  });

  it("puts_no_box_around_content_that_is_made_of_cards", () => {
    const shell = (code: string) => {
      const { container } = render(<Widget code={code} />);
      return {
        bare: container.querySelector(".md-diagram.bare") !== null,
        doc: container.querySelector("iframe")?.getAttribute("srcdoc") ?? "",
      };
    };
    const cards = shell(
      '<ab-grid><ab-stat label="a" value="1"></ab-stat></ab-grid>',
    );
    expect(cards.bare).toBe(true);
    expect(cards.doc).toContain('<body class="bare">');
    const plain = shell("<h2>hi</h2><button>go</button>");
    expect(plain.bare).toBe(false);
    expect(plain.doc).toContain("<body><h2>");
  });

  it("resizes_to_the_height_the_widget_reports", () => {
    const { frame, win } = setup();
    post(win, { type: "anybot-widget", kind: "height", h: 240 });
    expect(frame.style.height).toBe("240px");
    post(win, { type: "anybot-widget", kind: "height", h: 99999 });
    expect(frame.style.height).toBe("2000px");
  });

  it("sends_the_text_a_widget_asks_for", () => {
    const { frame, win, send } = setup();
    post(win, { type: "anybot-widget", kind: "send", text: "沒點就送" });
    expect(send).not.toHaveBeenCalled();
    frame.focus();
    post(win, { type: "anybot-widget", kind: "send", text: "  選 B " });
    expect(send).toHaveBeenCalledWith("選 B");
    post(win, { type: "anybot-widget", kind: "send", text: "   " });
    post(win, { type: "anybot-widget", kind: "send", text: "x".repeat(2001) });
    post(win, { type: "anybot-widget", kind: "send", text: 5 });
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("sends_at_most_one_message_in_a_short_while", () => {
    const { frame, win, send } = setup();
    frame.focus();
    post(win, { type: "anybot-widget", kind: "send", text: "一" });
    post(win, { type: "anybot-widget", kind: "send", text: "二" });
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("the_bridge_sends_only_right_after_the_person_acted", () => {
    const { frame } = setup();
    expect(frame.getAttribute("srcdoc") ?? "").toContain("userActivation");
  });

  it("ignores_messages_from_other_windows", () => {
    const { send } = setup();
    post(window, { type: "anybot-widget", kind: "send", text: "evil" });
    expect(send).not.toHaveBeenCalled();
  });

  it("does_nothing_without_a_provider", () => {
    const view = render(<Widget code="x" />);
    const frame = view.container.querySelector("iframe") as HTMLIFrameElement;
    post(frame.contentWindow, {
      type: "anybot-widget",
      kind: "send",
      text: "a",
    });
  });

  it("posts_new_theme_values_into_the_frame", () => {
    const { win } = setup();
    const spy = vi.spyOn(win as Window, "postMessage");
    document.documentElement.dataset.theme = "dark";
    return vi.waitFor(() => {
      expect(spy).toHaveBeenCalled();
      expect(spy.mock.calls[0]?.[0]).toMatchObject({ type: "anybot-theme" });
    });
  });
});

describe("widget fence", () => {
  it("shows_a_placeholder_while_the_fence_is_open", () => {
    const text = "```widget\n<b>half";
    const live = render(<Markdown text={text} streaming />);
    expect(live.container.querySelector("iframe")).toBeNull();
    expect(live.container.querySelector(".md-note")).not.toBeNull();
    cleanup();
    const done = render(<Markdown text={`${text}\n\`\`\``} />);
    expect(done.container.querySelector("iframe")).not.toBeNull();
  });
});

it("offers CSV outside the sandbox only for a focused frame and explicit confirmation", () => {
  const { frame, win } = setup();
  const data = {
    type: "anybot-widget",
    kind: "csv",
    rows: [
      ["name", "amount"],
      ["A", "-2"],
    ],
  };
  post(win, data);
  expect(document.querySelector(".widget-download")).toBeNull();
  frame.focus();
  post(win, data);
  expect(document.querySelector(".widget-download")).toBeTruthy();
});

it("exports text only, quotes formulas and keeps negative numbers numeric", async () => {
  const { widgetCsv } = await import("./exportCsv");
  expect(widgetCsv([[" =SUM(A1)", "-1.5", "a,b"]])).toBe(
    '\uFEFF\'=SUM(A1),-1.5,"a,b"',
  );
  expect(widgetCsv([[42]])).toBeNull();
  expect(widgetCsv([["a".repeat(2000001)]])).toBeNull();
});

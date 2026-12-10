//! Property tests for the fixed widget-speaks-for-the-person bug (#689): a widget cannot flood the chat or speak unclicked.
import { act, cleanup, render } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { MESSAGE_TYPE } from "./srcdoc";
import { MAX_TEXT, SEND_GAP_MS, Widget } from "./Widget";
import { WidgetActions } from "./WidgetActions";

afterEach(cleanup);

const asks = fc.array(
  fc.record({
    text: fc.constantFrom("a", " b ", "", "   ", "x".repeat(MAX_TEXT + 1)),
    gap: fc.integer({ min: 0, max: 2500 }),
    focused: fc.boolean(),
  }),
  { maxLength: 10 },
);

describe("Widget properties", () => {
  // bug: 7c875318
  it("passes a message on only when it is real, the person has clicked in the widget, and 1.5 seconds have passed since the last one", () => {
    fc.assert(
      fc.property(asks, (list) => {
        const send = vi.fn();
        const view = render(
          <WidgetActions.Provider value={{ send }}>
            <Widget code="<b>hi</b>" />
          </WidgetActions.Provider>,
        );
        const frame = view.container.querySelector(
          "iframe",
        ) as HTMLIFrameElement;
        const away = document.createElement("button");
        document.body.appendChild(away);
        let at = 0;
        let last = Number.NEGATIVE_INFINITY;
        const want: string[] = [];
        for (const a of list) {
          at += a.gap;
          if (a.focused) frame.focus();
          else away.focus();
          const text = a.text.trim();
          if (
            text &&
            text.length <= MAX_TEXT &&
            a.focused &&
            at - last >= SEND_GAP_MS
          ) {
            want.push(text);
            last = at;
          }
          const ev = new MessageEvent("message", {
            data: { type: MESSAGE_TYPE, kind: "send", text: a.text },
            source: frame.contentWindow as Window,
          });
          Object.defineProperty(ev, "timeStamp", { value: at });
          act(() => {
            window.dispatchEvent(ev);
          });
        }
        const got = send.mock.calls.map((c) => String(c[0]));
        view.unmount();
        away.remove();
        return JSON.stringify(got) === JSON.stringify(want);
      }),
    );
  });
});

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { PageDetail } from "../../lib/api/pages";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { MESSAGE_TYPE } from "../../ui/markdown/widget/srcdoc";
import { PageFrame } from "./PageFrame";

const BASE_PAGE: PageDetail = {
  id: "p_frame1",
  title: "Sales Report",
  summary: "Q4 numbers",
  bot_id: 2,
  thread_id: 9,
  version: 2,
  pinned: false,
  created_ms: 1700000000000,
  updated_ms: 1700000100000,
  code: "<style>.x{color:red}</style><script>console.log(1)</script><p>Revenue 42M</p>",
  versions: [
    { version: 2, title: "Sales Report", created_ms: 1700000100000 },
    { version: 1, title: "Sales Report", created_ms: 1700000000000 },
  ],
};

beforeEach(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("PageFrame", () => {
  it("toggles source view, copies code, downloads HTML, and restores an older version", async () => {
    const onRestore = vi.fn();
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: vi.fn().mockResolvedValue(undefined) },
    });
    const createUrl = vi
      .spyOn(URL, "createObjectURL")
      .mockReturnValue("blob:page");
    const revokeUrl = vi
      .spyOn(URL, "revokeObjectURL")
      .mockImplementation(() => undefined);
    const clickSpy = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => undefined);

    render(<PageFrame page={BASE_PAGE} onRestore={onRestore} />);

    // Toggle source and back to preview
    fireEvent.click(screen.getByLabelText(t("pages.viewSource")));
    expect(screen.getByText(/Revenue 42M/)).toBeTruthy();
    fireEvent.click(screen.getByLabelText(t("pages.viewPreview")));
    expect(screen.getByTitle("Sales Report")).toBeTruthy();

    // Copy source code
    fireEvent.click(screen.getByLabelText(t("pages.copyCode")));
    await waitFor(() => {
      expect(screen.getByLabelText(t("pages.copied"))).toBeTruthy();
    });

    // Download HTML
    fireEvent.click(screen.getByLabelText(t("pages.downloadHtml")));
    expect(createUrl).toHaveBeenCalledTimes(1);
    expect(clickSpy).toHaveBeenCalledTimes(1);
    expect(revokeUrl).toHaveBeenCalledWith("blob:page");

    // Pick older version and click restore
    fireEvent.click(screen.getByLabelText(t("pages.versionsLabel")));
    fireEvent.click(
      screen.getByRole("option", { name: t("pages.version", { v: 1 }) }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("pages.restore") }));
    expect(onRestore).toHaveBeenCalledWith(1);
  });

  it("saves page content as a memory note without scripts or styles", async () => {
    const net = fakeApi({
      "POST /memory": { id: 1, title: "Sales Report" },
    });
    render(<PageFrame page={BASE_PAGE} />);

    fireEvent.click(screen.getByLabelText(t("pages.saveAsNote")));
    await waitFor(() => {
      expect(screen.getByLabelText(t("pages.savedNote"))).toBeTruthy();
    });

    const call = net.called("POST /memory")[0];
    expect(call).toBeTruthy();
    const body = call.body as { title: string; body: string; bot?: number };
    expect(body.title).toBe("Sales Report");
    expect(body.bot).toBe(2);
    expect(body.body).toContain("Q4 numbers");
    expect(body.body).toContain("Revenue 42M");
    expect(body.body).not.toContain("console.log");
    expect(body.body).not.toContain("color:red");
    expect(body.body).toContain("#/pages/p_frame1");
  });

  it("keeps button unsaved when memory note creation fails", async () => {
    fakeApi({
      "POST /memory": () => reply(500, { error: "boom" }),
    });
    render(<PageFrame page={{ ...BASE_PAGE, summary: "", bot_id: null }} />);

    fireEvent.click(screen.getByLabelText(t("pages.saveAsNote")));
    await waitFor(() => {
      expect(screen.getByLabelText(t("pages.saveAsNote"))).toBeTruthy();
    });
  });

  it("forwards focused iframe anybot.send messages and throttles rapid repeats", () => {
    const onSend = vi.fn();
    render(<PageFrame page={BASE_PAGE} onSend={onSend} />);
    const iframe = screen.getByTitle("Sales Report") as HTMLIFrameElement;

    const fakeWin = {} as Window;
    Object.defineProperty(iframe, "contentWindow", {
      configurable: true,
      value: fakeWin,
    });

    const sendMsg = (data: unknown, source: MessageEventSource | null) => {
      act(() => {
        window.dispatchEvent(new MessageEvent("message", { data, source }));
      });
    };

    // Wrong source is ignored
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: "hi" }, window);
    expect(onSend).not.toHaveBeenCalled();

    // Unfocused iframe is ignored
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: "hi" }, fakeWin);
    expect(onSend).not.toHaveBeenCalled();

    // Focus iframe
    iframe.tabIndex = 0;
    iframe.focus();

    // Invalid payloads are ignored
    sendMsg({ type: "other", kind: "send", text: "hi" }, fakeWin);
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: 123 }, fakeWin);
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: "   " }, fakeWin);
    expect(onSend).not.toHaveBeenCalled();

    // Valid send passes through; immediate repeat is throttled
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: "  pick A  " }, fakeWin);
    sendMsg({ type: MESSAGE_TYPE, kind: "send", text: "pick B" }, fakeWin);
    expect(onSend).toHaveBeenCalledTimes(1);
    expect(onSend).toHaveBeenCalledWith("pick A");
  });
});

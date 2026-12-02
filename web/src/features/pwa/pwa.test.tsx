import {
  act,
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { updates } from "../../lib/pwa";
import type { Install } from "./InstallCard";
import { InstallCard } from "./InstallCard";
import { InstallDialog } from "./InstallDialog";
import { OfflineScreen } from "./OfflineScreen";
import { UpdateBanner } from "./UpdateBanner";

configure({ asyncUtilTimeout: 5000 });

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.location.hash = "";
});

const inst = (x: Partial<Install>): Install =>
  ({
    showCard: false,
    dialog: null,
    closeCard: vi.fn(),
    start: vi.fn(),
    closeDialog: vi.fn(),
    ...x,
  }) as unknown as Install;

describe("InstallCard", () => {
  it("renders nothing when hidden; install and later buttons call the hooks", () => {
    const { container } = render(<InstallCard install={inst({})} />);
    expect(container.textContent).toBe("");
    cleanup();
    const i = inst({ showCard: true });
    render(<InstallCard install={i} />);
    fireEvent.click(
      screen.getByRole("button", { name: t("pwa.card.install") }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("pwa.card.later") }));
    expect(i.start).toHaveBeenCalled();
    expect(i.closeCard).toHaveBeenCalled();
  });
});

describe("InstallDialog", () => {
  it.each([
    ["ios", "pwa.ios.title", "pwa.ios.add"],
    ["safari", "pwa.app.title", "pwa.safari.dock"],
    ["manual", "pwa.app.title", "pwa.manual.body"],
  ] as const)(
    "%s dialog shows its instructions and closes",
    (dialog, title, text) => {
      const i = inst({ dialog } as Partial<Install>);
      render(<InstallDialog install={i} />);
      expect(screen.getByRole("dialog", { name: t(title) })).toBeTruthy();
      expect(screen.getByText(t(text))).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: t("pwa.close") }));
      expect(i.closeDialog).toHaveBeenCalled();
    },
  );

  it("the https dialog sends you to the system settings", () => {
    const i = inst({ dialog: "https" } as Partial<Install>);
    render(<InstallDialog install={i} />);
    fireEvent.click(screen.getByRole("button", { name: t("pwa.https.go") }));
    expect(i.closeDialog).toHaveBeenCalled();
    expect(window.location.hash).toBe("#/manage/system");
  });

  it("renders nothing without a dialog", () => {
    const { container } = render(<InstallDialog install={inst({})} />);
    expect(container.textContent).toBe("");
  });
});

describe("OfflineScreen", () => {
  it("retry is disabled while waiting and re-enabled after", async () => {
    let finish: () => void = () => {};
    const retry = vi.fn(
      () =>
        new Promise<void>((r) => {
          finish = r;
        }),
    );
    render(<OfflineScreen retry={retry} />);
    fireEvent.click(
      screen.getByRole("button", { name: t("pwa.offline.retry") }),
    );
    const busy = screen.getByRole("button", {
      name: t("pwa.offline.busy"),
    }) as HTMLButtonElement;
    expect(busy.disabled).toBe(true);
    await act(async () => finish());
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("pwa.offline.retry") }),
      ).toBeTruthy(),
    );
    expect(retry).toHaveBeenCalledTimes(1);
  });
});

describe("UpdateBanner", () => {
  it("shows once an update is offered and hides when dismissed", () => {
    render(<UpdateBanner />);
    expect(screen.queryByRole("status")).toBeNull();
    act(() => updates.offer());
    expect(screen.getByText(t("pwa.update.new"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("pwa.card.later") }));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("the update button reloads the page when no worker is waiting", () => {
    const reload = vi.fn();
    vi.stubGlobal("location", { ...window.location, reload });
    render(<UpdateBanner />);
    act(() => updates.offer());
    fireEvent.click(screen.getByRole("button", { name: t("pwa.update.go") }));
    expect(reload).toHaveBeenCalled();
  });
});

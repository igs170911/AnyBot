import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type HttpsStatus } from "../../../lib/api";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { HttpsCard } from "./HttpsCard";
import { TrustPanel } from "./TrustPanel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const OFF: HttpsStatus = {
  enabled: false,
  custom: false,
  addresses: [],
  site_expires_ms: null,
  root_fingerprint_sha256: null,
};
const PRINT = Array.from({ length: 32 }, (_, i) =>
  (i + 16).toString(16).toUpperCase(),
).join(":");
const ON: HttpsStatus = {
  enabled: true,
  custom: false,
  addresses: ["https://10.0.0.25:7700", "https://mac.local:7700"],
  site_expires_ms: new Date(2027, 11, 2, 12).getTime(),
  root_fingerprint_sha256: PRINT,
};

describe("HttpsCard", () => {
  it("off_state_explains_what_http_blocks_and_offers_the_switch", async () => {
    vi.spyOn(api, "httpsStatus").mockResolvedValue(OFF);
    render(<HttpsCard />);
    expect(await screen.findByText("http")).toBeTruthy();
    expect(screen.getByText(/安裝成 App/)).toBeTruthy();
    expect(screen.getByText(/系統通知/)).toBeTruthy();
    expect(screen.getByText(/直接複製到剪貼簿/)).toBeTruthy();
    expect(screen.getByText(/每台裝置信任一次就好/)).toBeTruthy();
    expect(screen.getByText(/改用我自己的憑證/)).toBeTruthy();
    expect(screen.queryByText("讓裝置信任 AnyBot（每台一次）")).toBeNull();
  });

  it("switching_on_calls_the_api_and_shows_the_trust_steps", async () => {
    vi.spyOn(api, "httpsStatus").mockResolvedValue(OFF);
    const set = vi.spyOn(api, "setHttps").mockResolvedValue(ON);
    render(<HttpsCard />);
    fireEvent.click(await screen.findByRole("switch", { name: "https" }));
    fireEvent.click(await screen.findByRole("button", { name: /其他/ }));
    expect(await screen.findByText("https://mac.local:7700")).toBeTruthy();
    expect(set).toHaveBeenCalledWith(true);
    expect(screen.getByText(/到 2027年12月2日/)).toBeTruthy();
    expect(screen.getByText(/快到期會自動重發/)).toBeTruthy();
    expect(screen.getByText(/SHA-256 10:11:12:…:2D:2E:2F/)).toBeTruthy();
    expect(screen.getByText("讓裝置信任 AnyBot（每台一次）")).toBeTruthy();
    // on a plain http page the new address has a button to go there
    expect(
      screen.getByRole("button", { name: /前往 https 網址/ }),
    ).toBeTruthy();
  });

  it("on_state_tabs_switch_the_steps_and_the_qr", async () => {
    vi.spyOn(api, "httpsStatus").mockResolvedValue(ON);
    render(<HttpsCard />);
    const qr = async () =>
      (await screen.findByAltText("下載根憑證的 QR code")).getAttribute("src");
    expect(await qr()).toBe("/api/system/https/qr?kind=mobileconfig");
    // a Mac installs the same profile as an iPhone, by clicking
    expect(screen.getByRole("link", { name: /下載描述檔/ })).toBeTruthy();
    expect(screen.getByText(/搜尋「描述檔」/)).toBeTruthy();
    // for people who use Terminal, one line checked against the fingerprint
    expect(screen.queryByText(/add-trusted-cert/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /會用終端機/ }));
    expect(screen.getByText(/add-trusted-cert/).textContent).toContain(PRINT);
    expect(screen.getByRole("button", { name: "複製指令" })).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Android"));
    expect(
      await screen.findByRole("link", { name: /下載根憑證/ }),
    ).toBeTruthy();
    await waitFor(async () =>
      expect(await qr()).toBe("/api/system/https/qr?kind=cer"),
    );
    expect(screen.queryByRole("button", { name: /會用終端機/ })).toBeNull();
    fireEvent.click(screen.getByLabelText("iPhone／iPad"));
    await waitFor(async () =>
      expect(await qr()).toBe("/api/system/https/qr?kind=mobileconfig"),
    );
    expect(screen.getByRole("link", { name: /下載描述檔/ })).toBeTruthy();
    expect(screen.getByText(/憑證信任設定/)).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Android"));
    expect(await screen.findByText(/安裝憑證 › CA 憑證/)).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Windows"));
    expect(await screen.findByText(/受信任的根憑證授權單位/)).toBeTruthy();
  });

  it("custom_certificate_hides_the_trust_steps", async () => {
    vi.spyOn(api, "httpsStatus").mockResolvedValue({ ...ON, custom: true });
    render(<HttpsCard />);
    expect(await screen.findByText(/你上傳的憑證/)).toBeTruthy();
    expect(screen.queryByText("讓裝置信任 AnyBot（每台一次）")).toBeNull();
  });

  it("shows_the_error_when_enabling_fails", async () => {
    vi.spyOn(api, "httpsStatus").mockResolvedValue(OFF);
    vi.spyOn(api, "setHttps").mockRejectedValue(new Error("x"));
    render(<HttpsCard />);
    fireEvent.click(await screen.findByRole("switch", { name: "https" }));
    await waitFor(() => expect(currentToasts()[0]?.text).toBe("沒存上：x"));
    resetToasts();
  });
});

describe("TrustPanel", () => {
  it("says_this_device_is_trusted_only_when_told_so", () => {
    const { rerender } = render(
      <TrustPanel address="https://a:1" trusted={false} fingerprint={null} />,
    );
    expect(screen.queryByText("這台已信任")).toBeNull();
    rerender(<TrustPanel address="https://a:1" trusted fingerprint={null} />);
    expect(screen.getByText("這台已信任")).toBeTruthy();
  });
});

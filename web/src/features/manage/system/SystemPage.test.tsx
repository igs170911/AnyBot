import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { getLang, setLang, t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { SystemPage } from "./SystemPage";

const chime = vi.hoisted(() => ({ prime: vi.fn(), play: vi.fn(() => true) }));
vi.mock("../../../lib/chime", () => ({
  primeChime: chime.prime,
  playChime: chime.play,
  primeOnFirstGesture: vi.fn(),
}));

const HTTPS_OFF = {
  enabled: false,
  custom: false,
  addresses: [],
  site_expires_ms: null,
  root_fingerprint_sha256: null,
};

function base() {
  return {
    "GET /settings/:key": (_b: unknown, p: Record<string, string>) => ({
      value:
        p.key === "files.max_mb"
          ? 50
          : p.key === "files.temp_keep_hours"
            ? 0
            : "light",
      source: "db",
    }),
    "PUT /settings/:key": { value: 1, source: "db" },
    "GET /system/https": HTTPS_OFF,
    "GET /gate/sandbox/status": { engine: "landlock", available: true },
    "GET /system/storage": {
      path: "/data",
      total: 10,
      parts: [{ id: "files", bytes: 10 }],
    },
    "GET /files/usage": {
      bytes: 2048,
      files: 2,
      biggest: [{ name: "big.png", bytes: 1500 }],
    },
    "GET /history/system": { changes: [] },
    "GET /backups": {
      items: [],
      running: false,
      last: null,
      dir: "/d",
      default_dir: "/d",
    },
    "GET /system/needs": {
      needs: { items: [{ id: "browser", state: "ok" }], manager: "pacman" },
      ask_password: false,
    },
  };
}

beforeEach(() => {
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
});
/** The page with both folded groups opened. */
function show() {
  const r = render(<SystemPage />);
  for (const g of ["system.group.more", "system.group.machine"] as const)
    fireEvent.click(screen.getByRole("button", { name: t(g) }));
  return r;
}

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
  setLang("zh-TW");
});

describe("SystemPage layout", () => {
  // FR-set-UX
  it("shows_only_appearance_notify_and_backup_until_a_group_is_opened", async () => {
    fakeApi(base());
    render(<SystemPage />);
    await screen.findByLabelText(t("system.theme.dark"));
    const titles = screen
      .getAllByRole("heading", { level: 2 })
      .map((h) => h.textContent);
    expect(titles).toEqual([
      t("system.theme.appearance"),
      t("notify.title"),
      t("backup.title"),
    ]);
    expect(screen.queryByText(t("system.https.title"))).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("system.group.more") }),
    );
    expect(await screen.findByText(t("system.https.title"))).toBeTruthy();
    expect(screen.getByText(t("system.diag.title"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("system.group.machine") }),
    );
    expect(await screen.findByText(t("system.needs.title"))).toBeTruthy();
  });

  it("a_link_to_https_opens_the_connection_group", async () => {
    fakeApi(base());
    render(<SystemPage sub="https" />);
    expect(await screen.findByText(t("system.https.title"))).toBeTruthy();
    expect(screen.queryByText(t("system.needs.title"))).toBeNull();
  });

  // FR-set-26: the dot stays in sight on the folded group
  it("the_update_dot_shows_on_the_folded_group", async () => {
    fakeApi({
      ...base(),
      "GET /system/update": {
        current: "0.1.0",
        source_set: true,
        auto_check: true,
        checked: null,
        available: true,
        last: null,
      },
    });
    render(<SystemPage />);
    const group = screen.getByRole("button", {
      name: new RegExp(t("system.group.more")),
    });
    await waitFor(() =>
      expect(group.querySelector(".ui-dot")?.getAttribute("aria-label")).toBe(
        t("update.dot"),
      ),
    );
    expect(group.getAttribute("aria-expanded")).toBe("false");
  });

  it("the_sound_switch_and_the_notify_dialog_live_in_the_notify_card", async () => {
    fakeApi(base());
    render(<SystemPage />);
    const sound = screen.getByRole("switch", { name: t("notify.card.sound") });
    const before = sound.getAttribute("aria-checked");
    fireEvent.click(sound);
    expect(sound.getAttribute("aria-checked")).not.toBe(before);
    fireEvent.click(sound);
    // FR-set-16: 試聽 plays the chime even where system notifications cannot
    fireEvent.click(
      screen.getByRole("button", { name: t("notify.previewAria") }),
    );
    expect(chime.prime).toHaveBeenCalledTimes(1);
    expect(chime.play).toHaveBeenCalledTimes(1);
    fireEvent.click(
      screen.getByRole("button", { name: t("notify.card.open") }),
    );
    // the dialog has no sound switch of its own
    expect(
      screen.getAllByRole("switch", { name: t("notify.card.sound") }),
    ).toHaveLength(1);
    expect(
      screen.getByRole("dialog", { name: t("notify.title") }),
    ).toBeTruthy();
  });
});

describe("SystemPage cards", () => {
  // FR-set-9
  it("choosing_a_theme_saves_it_and_paints_the_page", async () => {
    const api = fakeApi(base());
    render(<SystemPage />);
    const dark = await screen.findByLabelText(t("system.theme.dark"));
    fireEvent.click(dark);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]?.body).toEqual({
        value: "dark",
      }),
    );
    expect(api.called("PUT /settings/:key")[0].path).toBe(
      "/settings/appearance.theme",
    );
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("a_rejected_theme_save_puts_the_old_theme_back", async () => {
    fakeApi({ ...base(), "PUT /settings/:key": () => reply(500, {}) });
    render(<SystemPage />);
    fireEvent.click(await screen.findByLabelText(t("system.theme.dark")));
    await waitFor(() =>
      expect(
        (screen.getByLabelText(t("system.theme.light")) as HTMLInputElement)
          .checked,
      ).toBe(true),
    );
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  // FR-set-13
  it("choosing_english_switches_the_language_and_saves_it", async () => {
    const api = fakeApi(base());
    render(<SystemPage />);
    fireEvent.click(await screen.findByLabelText(t("system.language.en")));
    await waitFor(() => expect(getLang()).toBe("en"));
    expect(
      api
        .called("PUT /settings/:key")
        .some((c) => c.path === "/settings/appearance.language"),
    ).toBe(true);
  });

  it("a_rejected_language_save_keeps_the_old_language", async () => {
    fakeApi({ ...base(), "PUT /settings/:key": () => reply(500, {}) });
    render(<SystemPage />);
    fireEvent.click(await screen.findByLabelText(t("system.language.en")));
    await waitFor(() =>
      expect(
        (screen.getByLabelText(t("system.language.zh")) as HTMLInputElement)
          .checked,
      ).toBe(true),
    );
    expect(getLang()).toBe("zh-TW");
  });

  it("sandbox_card_names_the_engine_or_warns_when_missing", async () => {
    const api = fakeApi(base());
    const { unmount } = show();
    expect(await screen.findByText(t("system.sandbox.landlock"))).toBeTruthy();
    unmount();
    api.on("GET /gate/sandbox/status", { engine: "none", available: false });
    show();
    expect(await screen.findByTestId("sandbox-missing")).toBeTruthy();
  });

  it("sandbox_card_reports_a_failed_load", async () => {
    fakeApi({ ...base(), "GET /gate/sandbox/status": () => reply(500) });
    show();
    expect(
      await screen.findByText(t("system.sandbox.loadFailed")),
    ).toBeTruthy();
  });

  // FR-out-14
  it("files_card_shows_usage_and_saves_a_valid_limit_on_blur", async () => {
    const api = fakeApi(base());
    show();
    expect(await screen.findByText("big.png")).toBeTruthy();
    expect(screen.getByTestId("files-used").textContent).toContain("2");
    const box = (await screen.findByLabelText(
      t("system.files.max"),
    )) as HTMLInputElement;
    await waitFor(() => expect(box.value).toBe("50"));
    fireEvent.change(box, { target: { value: "0" } });
    fireEvent.blur(box);
    fireEvent.change(box, { target: { value: "80" } });
    fireEvent.blur(box);
    await waitFor(() =>
      expect(
        api
          .called("PUT /settings/:key")
          .filter((c) => c.path === "/settings/files.max_mb")
          .map((c) => c.body),
      ).toEqual([{ value: 80 }]),
    );
    const keepBox = (await screen.findByLabelText(
      t("system.files.tempKeep"),
    )) as HTMLInputElement;
    await waitFor(() => expect(keepBox.value).toBe("0"));
    fireEvent.change(keepBox, { target: { value: "-1" } });
    fireEvent.blur(keepBox);
    fireEvent.change(keepBox, { target: { value: "24" } });
    fireEvent.blur(keepBox);
    fireEvent.change(keepBox, { target: { value: "0" } });
    fireEvent.blur(keepBox);
    await waitFor(() =>
      expect(
        api
          .called("PUT /settings/:key")
          .filter((c) => c.path === "/settings/files.temp_keep_hours")
          .map((c) => c.body),
      ).toEqual([{ value: 24 }, { value: 0 }]),
    );
  });

  it("files_and_storage_cards_say_when_loading_fails", async () => {
    fakeApi({
      ...base(),
      "GET /files/usage": () => reply(500),
      "GET /system/storage": () => reply(500),
    });
    show();
    expect(await screen.findByText(t("system.files.loadFailed"))).toBeTruthy();
    expect(screen.getByText(t("system.storage.loadFailed"))).toBeTruthy();
  });

  it("copying_the_data_path_confirms_with_a_toast", async () => {
    fakeApi(base());
    const writeText = vi.fn(async () => undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    vi.stubGlobal("isSecureContext", true);
    show();
    fireEvent.click(
      await screen.findByRole("button", { name: t("system.storage.copy") }),
    );
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("/data"));
  });

  it("diagnostics_send_posts_a_test_event_and_shows_errors", async () => {
    const api = fakeApi({
      ...base(),
      "POST /test-event": () => reply(400, { error: "nope" }),
    });
    show();
    fireEvent.click(
      screen.getByRole("button", { name: t("system.diag.send") }),
    );
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    const body = api.called("POST /test-event")[0].body as {
      client_id: string;
      text: string;
    };
    expect(body.client_id).toMatch(/^[0-9a-f]{24}$/);
    expect(body.text.length).toBeGreaterThan(0);
  });

  it("reverting_a_change_in_history_reloads_the_cards", async () => {
    const api = fakeApi({
      ...base(),
      "GET /history/system": {
        changes: [
          {
            seq: 7,
            at_ms: 1,
            kind: "field",
            key: "appearance.theme",
            actor: "owner",
            before: "light",
            after: "dark",
            restorable: true,
          },
        ],
      },
      "POST /history/:seq/revert": { ok: true },
    });
    show();
    await screen.findByLabelText(t("system.theme.dark"));
    fireEvent.click(screen.getByText(t("ui.history.title")));
    const btn = await screen.findByRole("button", {
      name: /^(還原 |Restore )/i,
    });
    const before = api.called("GET /system/https").length;
    fireEvent.click(btn);
    await waitFor(() =>
      expect(api.called("POST /history/:seq/revert")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(api.called("GET /system/https").length).toBe(before + 1),
    );
  });
});

describe("HttpsCard custom certificate", () => {
  it("uploading_a_certificate_and_key_posts_both_files", async () => {
    const api = fakeApi({
      ...base(),
      "POST /system/https/custom": () => ({
        ...HTTPS_OFF,
        enabled: true,
        custom: true,
        addresses: ["https://a:1"],
      }),
    });
    show();
    fireEvent.click(await screen.findByText(t("system.https.custom")));
    const submit = screen.getByRole("button", { name: t("system.cert.use") });
    expect((submit as HTMLButtonElement).disabled).toBe(true);
    const [cert, key] = Array.from(
      document.querySelectorAll<HTMLInputElement>('input[type="file"]'),
    );
    fireEvent.change(cert, {
      target: { files: [new File(["CERT"], "a.pem")] },
    });
    fireEvent.change(key, { target: { files: [new File(["KEY"], "a.key")] } });
    fireEvent.click(submit);
    await waitFor(() =>
      expect(api.called("POST /system/https/custom")[0]?.body).toEqual({
        cert_pem: "CERT",
        key_pem: "KEY",
      }),
    );
    expect(await screen.findByText(t("system.https.useOwn"))).toBeTruthy();
  });

  it("a_rejected_upload_shows_the_server_message_and_cancel_closes_the_form", async () => {
    fakeApi({
      ...base(),
      "POST /system/https/custom": () => reply(400, { error: "bad pem" }),
    });
    show();
    fireEvent.click(await screen.findByText(t("system.https.custom")));
    const [cert, key] = Array.from(
      document.querySelectorAll<HTMLInputElement>('input[type="file"]'),
    );
    fireEvent.change(cert, { target: { files: [new File(["C"], "a.pem")] } });
    fireEvent.change(key, { target: { files: [new File(["K"], "a.key")] } });
    fireEvent.click(screen.getByRole("button", { name: t("system.cert.use") }));
    await waitFor(() => expect(screen.getAllByRole("alert").length).toBe(1));
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(document.querySelector(".net-custom")).toBeNull();
  });

  it("dropping_a_custom_certificate_calls_delete", async () => {
    const api = fakeApi({
      ...base(),
      "GET /system/https": {
        ...HTTPS_OFF,
        enabled: true,
        custom: true,
        addresses: ["https://a:1"],
        site_expires_ms: 1,
      },
      "DELETE /system/https/custom": HTTPS_OFF,
    });
    show();
    fireEvent.click(await screen.findByText(t("system.https.useOwn")));
    await waitFor(() =>
      expect(api.called("DELETE /system/https/custom")).toHaveLength(1),
    );
  });

  it("copying_the_fingerprint_flips_the_button_label", async () => {
    fakeApi({
      ...base(),
      "GET /system/https": {
        ...HTTPS_OFF,
        enabled: true,
        addresses: ["https://a:1"],
        root_fingerprint_sha256: "AA:BB:CC",
      },
    });
    const writeText = vi.fn(async () => undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    vi.stubGlobal("isSecureContext", true);
    show();
    fireEvent.click(await screen.findByText(t("system.https.copy")));
    expect(await screen.findByText(t("system.https.copied"))).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith("AA:BB:CC");
  });
});

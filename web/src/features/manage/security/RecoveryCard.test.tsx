import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { RecoveryCard } from "./RecoveryCard";
import { SecurityPage } from "./SecurityPage";

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const WORDS = Array.from({ length: 24 }, (_, i) => `word${i + 1}`);

describe("RecoveryCard", () => {
  it("first_time_it_shows_the_words_and_saved_acknowledges", async () => {
    const api = fakeApi({
      "POST /secrets/recovery/show": { words: WORDS },
      "POST /secrets/recovery/acknowledge": null,
    });
    const onChanged = vi.fn();
    render(
      <RecoveryCard acknowledged={false} locked={null} onChanged={onChanged} />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.show") }),
    );
    expect(await screen.findByText("word24")).toBeTruthy();
    expect(api.called("POST /secrets/recovery/show")[0].body).toEqual({
      password: "",
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.saved") }),
    );
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    expect(api.called("POST /secrets/recovery/acknowledge")).toHaveLength(1);
    expect(screen.queryByText("word1")).toBeNull();
  });

  it("copying_the_words_joins_them_with_spaces", async () => {
    fakeApi({ "POST /secrets/recovery/show": { words: WORDS } });
    const writeText = vi.fn(async () => undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    vi.stubGlobal("isSecureContext", true);
    render(
      <RecoveryCard acknowledged={false} locked={null} onChanged={vi.fn()} />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.show") }),
    );
    await screen.findByText("word1");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.copy") }),
    );
    expect(await screen.findByText(t("security.recovery.copied"))).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith(WORDS.join(" "));
  });

  // FR-set-21
  it("once_acknowledged_showing_again_asks_for_the_password_and_can_hide", async () => {
    const api = fakeApi({ "POST /secrets/recovery/show": { words: WORDS } });
    render(<RecoveryCard acknowledged locked={null} onChanged={vi.fn()} />);
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.again") }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.cancel") }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.again") }),
    );
    fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
      target: { value: "pw" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.showBtn") }),
    );
    expect(await screen.findByText("word3")).toBeTruthy();
    expect(api.called("POST /secrets/recovery/show")[0].body).toEqual({
      password: "pw",
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.hideWords") }),
    );
    expect(screen.queryByText("word3")).toBeNull();
  });

  it("a_wrong_password_shows_the_error", async () => {
    fakeApi({
      "POST /secrets/recovery/show": () => reply(403, { error: "no" }),
    });
    render(<RecoveryCard acknowledged locked={null} onChanged={vi.fn()} />);
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.again") }),
    );
    fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
      target: { value: "x" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.showBtn") }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  // FR-set-21
  it("a_locked_store_opens_the_restore_box_and_unlock_posts_the_words", async () => {
    const api = fakeApi({ "POST /secrets/recovery/restore": null });
    const onChanged = vi.fn();
    render(
      <RecoveryCard acknowledged locked="key_mismatch" onChanged={onChanged} />,
    );
    expect(screen.getAllByRole("alert").length).toBeGreaterThan(0);
    const box = screen.getByLabelText(
      t("security.recovery.wordsLabel"),
    ) as HTMLTextAreaElement;
    const unlock = screen.getByRole("button", {
      name: t("security.recovery.unlock"),
    }) as HTMLButtonElement;
    expect(unlock.disabled).toBe(true);
    fireEvent.change(box, { target: { value: "a b c" } });
    fireEvent.click(unlock);
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    expect(api.called("POST /secrets/recovery/restore")[0].body).toEqual({
      words: "a b c",
    });
    expect(box.value).toBe("");
  });
});

describe("SecurityPage", () => {
  it("shows_secrets_recovery_and_the_template_rules_together", async () => {
    fakeApi({
      "GET /secrets": {
        secrets: [],
        locked: null,
        recovery_acknowledged: false,
      },
      "GET /bots": { bots: [] },
      "GET /gate/rules": { rules: [] },
    });
    render(<SecurityPage />);
    expect(await screen.findByText(t("security.recovery.title"))).toBeTruthy();
    expect(screen.getByText(t("gate.rules.templateTitle"))).toBeTruthy();
    expect(
      screen.getByRole("heading", { name: t("security.card.title") }),
    ).toBeTruthy();
  });
});

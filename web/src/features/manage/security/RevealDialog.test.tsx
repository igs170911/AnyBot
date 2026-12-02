import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { type Secret, secretsApi } from "../../../lib/secretsApi";
import { RevealDialog } from "./RevealDialog";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const SECRET: Secret = {
  id: 1,
  kind: "command_key",
  name: "github",
  env_name: "GITHUB_TOKEN",
  hint: "",
  meta: {},
  bots: [],
  created_ms: 0,
  updated_ms: 0,
  last_used: null,
  used_by: [],
};

describe("RevealDialog", () => {
  it("closes 60 seconds after showing even when the parent keeps re-rendering", async () => {
    vi.useFakeTimers();
    vi.spyOn(secretsApi, "reveal").mockResolvedValue({
      value: "s3cret",
      totp_code: null,
      totp_left: null,
    });
    const first = vi.fn();
    const view = render(<RevealDialog secret={SECRET} onClose={first} />);
    fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
      target: { value: "pw" },
    });
    await act(async () => {
      fireEvent.click(
        screen.getByRole("button", { name: t("security.reveal.show") }),
      );
    });
    expect(screen.getByText("s3cret")).toBeTruthy();

    // The parent re-renders with a fresh onClose every 20 seconds.
    const later = vi.fn();
    for (let i = 0; i < 2; i++) {
      act(() => vi.advanceTimersByTime(20_000));
      view.rerender(<RevealDialog secret={SECRET} onClose={later} />);
    }
    act(() => vi.advanceTimersByTime(20_001));
    expect(first).not.toHaveBeenCalled();
    expect(later).toHaveBeenCalledTimes(1);
  });
});

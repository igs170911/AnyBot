import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { SetupFrame } from "./SetupFrame";
import { StepKey } from "./StepKey";

afterEach(cleanup);

const WORDS = Array.from({ length: 24 }, (_, i) => `w${i}`);

describe("StepKey", () => {
  // FR-set-29, FR-set-21: the words once at the end, then 「我已經存好了」
  it("shows_the_words_then_goes_on_once_saved", async () => {
    const api = fakeApi({
      "POST /secrets/recovery/show": { words: WORDS },
      "POST /secrets/recovery/acknowledge": {},
    });
    const done = vi.fn();
    render(
      <SetupFrame step={4}>
        <StepKey done={done} />
      </SetupFrame>,
    );
    expect(
      screen.getByRole("heading", { name: t("setup.step4Title") }),
    ).toBeTruthy();
    expect(screen.getByRole("img").getAttribute("aria-label")).toBe(
      t("setup.stepOf", { step: 3 }),
    );
    const list = await screen.findByRole("list", {
      name: t("security.recovery.wordsAria"),
    });
    expect(list.querySelectorAll("li")).toHaveLength(24);
    fireEvent.click(
      screen.getByRole("button", { name: t("security.recovery.saved") }),
    );
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(api.called("POST /secrets/recovery/acknowledge")).toHaveLength(1);
  });

  it("can_be_put_off_without_saying_it_was_saved", async () => {
    const api = fakeApi({ "POST /secrets/recovery/show": { words: WORDS } });
    const done = vi.fn();
    render(<StepKey done={done} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("setup.keyLater") }),
    );
    expect(done).toHaveBeenCalled();
    expect(api.called("POST /secrets/recovery/acknowledge")).toHaveLength(0);
  });

  it("goes_on_when_the_words_cannot_be_shown_here", async () => {
    fakeApi({ "POST /secrets/recovery/show": reply(401, {}) });
    const done = vi.fn();
    render(<StepKey done={done} />);
    await waitFor(() => expect(done).toHaveBeenCalled());
  });
});

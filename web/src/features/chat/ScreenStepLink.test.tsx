import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closeLive, useLive } from "../../lib/liveStore";
import { Steps } from "./Steps";

afterEach(() => {
  cleanup();
  closeLive();
});

const step = (state: string) => ({
  id: "s1",
  name: "computer",
  args: { action: "click" },
  state,
  result: null,
  duration_ms: null,
  seq: 1,
});

const Probe = () => <i data-testid="live">{JSON.stringify(useLive())}</i>;

describe("a computer step", () => {
  // FR-scr-14
  it("running_opens_the_screen_it_works_on_and_finished_does_not", async () => {
    fakeApi({
      "GET /machines": {
        machines: [
          {
            id: 1,
            ref: "host",
            name: "studio",
            alias: "",
            is_host: true,
            online: true,
            caps: null,
            version: "",
            needs_update: false,
            last_seen_ms: null,
            fingerprint: "",
          },
        ],
        host_version: "1",
      },
    });
    const { rerender } = render(
      <>
        <Steps steps={[step("running") as never]} />
        <Probe />
      </>,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: t("threads.live.open") }),
    );
    expect(screen.getByTestId("live").textContent).toContain('"machine":1');
    rerender(
      <>
        <Steps steps={[step("done") as never]} />
        <Probe />
      </>,
    );
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
  });
});

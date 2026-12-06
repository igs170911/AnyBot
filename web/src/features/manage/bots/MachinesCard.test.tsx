import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import type { Machine } from "../../../lib/machinesApi";
import "../../../ui/select.testutil";
import { pick } from "../../../ui/select.testutil";
import { allowedOf, MachinesCard } from "./MachinesCard";

vi.mock("../../../lib/eventStream", () => ({ onServerEvent: () => () => {} }));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const base: Machine = {
  id: 1,
  ref: "host",
  name: "studio",
  alias: "",
  is_host: true,
  online: true,
  caps: null,
  version: "",
  needs_update: false,
  older: false,
  can_update: false,
  updating: false,
  last_seen_ms: null,
  fingerprint: "",
};
const NAS: Machine = { ...base, id: 2, ref: "2", name: "nas", is_host: false };

describe("MachinesCard", () => {
  // FR-mach-11
  it("reads_the_list_from_the_setting_text", () => {
    expect(allowedOf({})).toEqual([]);
    expect(
      allowedOf({ "bot.machines": { value: '["2","3"]', source: "bot" } }),
    ).toEqual(["2", "3"]);
    expect(
      allowedOf({ "bot.machines": { value: "nonsense", source: "bot" } }),
    ).toEqual([]);
    expect(
      allowedOf({ "bot.machines": { value: "5", source: "bot" } }),
    ).toEqual([]);
  });

  // FR-mach-11
  it("shows_nothing_while_the_host_is_alone", async () => {
    const api = fakeApi({
      "GET /machines": { machines: [base], host_version: "1" },
    });
    const { container } = render(<MachinesCard settings={{}} set={vi.fn()} />);
    await waitFor(() => expect(api.called("GET /machines")).toHaveLength(1));
    expect(container.textContent).toBe("");
  });

  // FR-mach-11
  it("chooses_the_default_and_which_hands_the_bot_may_use", async () => {
    fakeApi({ "GET /machines": { machines: [base, NAS], host_version: "1" } });
    const set = vi.fn();
    render(
      <MachinesCard
        settings={{
          "bot.machines": { value: "[]", source: "default" },
          "bot.machine_default": { value: "host", source: "default" },
        }}
        set={set}
      />,
    );
    const toggle = await screen.findByRole("switch", {
      name: t("machines.bot.may", { name: "nas" }),
    });
    fireEvent.click(toggle);
    expect(set).toHaveBeenCalledWith(
      "bot.machines",
      '["2"]',
      t("machines.bot.title"),
    );
    pick(t("machines.bot.default"), "nas");
    expect(set).toHaveBeenCalledWith(
      "bot.machine_default",
      "2",
      t("machines.bot.default"),
    );
  });

  it("taking_a_hand_off_the_list_removes_only_it", async () => {
    fakeApi({ "GET /machines": { machines: [base, NAS], host_version: "1" } });
    const set = vi.fn();
    render(
      <MachinesCard
        settings={{ "bot.machines": { value: '["2","3"]', source: "bot" } }}
        set={set}
      />,
    );
    fireEvent.click(
      await screen.findByRole("switch", {
        name: t("machines.bot.may", { name: "nas" }),
      }),
    );
    expect(set).toHaveBeenCalledWith(
      "bot.machines",
      '["3"]',
      t("machines.bot.title"),
    );
  });
});

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "./api";
import { fakeApi } from "./fakeApi.testutil";
import type { Machine } from "./machinesApi";
import { machineName, machineOptions, useMachines } from "./useMachines";

let tap: ((e: ServerEvent) => void) | null = null;
vi.mock("./eventStream", () => ({
  onServerEvent: (fn: (e: ServerEvent) => void) => {
    tap = fn;
    return () => {
      tap = null;
    };
  },
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const m = (
  id: number,
  ref: string,
  name: string,
  is_host = false,
): Machine => ({
  id,
  ref,
  name,
  alias: "",
  is_host,
  online: true,
  caps: null,
  version: "",
  needs_update: false,
  older: false,
  can_update: false,
  updating: false,
  last_seen_ms: null,
  fingerprint: "",
});

function Names() {
  const list = useMachines();
  return <p>{list.map((x) => x.name).join(",")}</p>;
}

describe("useMachines", () => {
  // FR-mach-13
  it("loads_the_machines_names_a_rules_machine_and_reloads_on_a_change", async () => {
    const api = fakeApi({
      "GET /machines": {
        machines: [m(1, "host", "studio", true), m(2, "2", "nas")],
        host_version: "1",
      },
    });
    render(<Names />);
    expect(await screen.findByText("studio,nas")).toBeTruthy();
    expect(machineName("2")).toBe("nas");
    expect(machineName("9")).toBe("9");
    api.on("GET /machines", {
      machines: [m(1, "host", "studio", true)],
      host_version: "1",
    });
    act(() => tap?.({ kind: "machine.changed" } as ServerEvent));
    expect(await screen.findByText("studio")).toBeTruthy();
  });

  // FR-mach-13
  it("offers_all_the_host_every_hand_and_keeps_an_unknown_one", () => {
    const list = [m(1, "host", "studio", true), m(2, "2", "nas")];
    const label = (r: string) => `<${r}>`;
    expect(machineOptions(list, "*", label).map((o) => o.value)).toEqual([
      "*",
      "host",
      "2",
    ]);
    expect(machineOptions(list, "7", label).map((o) => o.value)).toEqual([
      "*",
      "host",
      "2",
      "7",
    ]);
  });
});

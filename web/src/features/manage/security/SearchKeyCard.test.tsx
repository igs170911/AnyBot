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
import type { Secret } from "../../../lib/secretsApi";
import { resetToasts } from "../../../ui/toastStore";
import {
  botsWithout,
  EXA_KEY,
  EXA_KEYS_URL,
  exaKeyOf,
  SearchKeyCard,
} from "./SearchKeyCard";

vi.mock("../../../lib/eventStream", () => ({
  onServerEvent: () => () => {},
}));

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const BOTS = {
  bots: [
    { id: 7, name: "Ann", kind: "bot" },
    { id: 8, name: "Bob", kind: "bot" },
    { id: 9, name: "Team", kind: "group" },
  ],
};

function secret(over: Partial<Secret>): Secret {
  return {
    id: 3,
    kind: "command_key",
    name: EXA_KEY,
    env_name: EXA_KEY,
    hint: "",
    meta: {},
    bots: [7, 8],
    created_ms: 0,
    updated_ms: 0,
    last_used: null,
    used_by: [],
    ...over,
  };
}

const list = (secrets: Secret[]) => ({
  secrets,
  locked: null,
  recovery_acknowledged: true,
});

describe("exaKeyOf / botsWithout", () => {
  it("finds_the_command_key_by_name_and_the_bots_left_out", () => {
    const k = secret({ bots: [7] });
    expect(exaKeyOf([secret({ kind: "service_key" }), k])).toBe(k);
    expect(exaKeyOf([secret({ name: "OTHER" })])).toBeUndefined();
    expect(botsWithout(k, [7, 8])).toEqual([8]);
    expect(botsWithout(undefined, [7])).toEqual([7]);
  });
});

describe("SearchKeyCard", () => {
  it("links_to_get_a_key_and_saves_a_new_one_for_every_bot", async () => {
    const api = fakeApi({
      "GET /secrets": list([]),
      "GET /bots": BOTS,
      "POST /secrets": { secret: secret({}) },
    });
    render(<SearchKeyCard />);
    const link = screen.getByRole("link", {
      name: t("security.search.getKey"),
    });
    expect(link.getAttribute("href")).toBe(EXA_KEYS_URL);
    expect(link.getAttribute("target")).toBe("_blank");
    const field = await screen.findByLabelText(t("security.search.label"));
    fireEvent.change(field, { target: { value: " exa-123 " } });
    api.on("GET /secrets", list([secret({})]));
    fireEvent.click(screen.getByRole("button", { name: t("common.save") }));
    await waitFor(() => expect(api.called("POST /secrets")).toHaveLength(1));
    expect(api.called("POST /secrets")[0].body).toMatchObject({
      kind: "command_key",
      name: EXA_KEY,
      env_name: EXA_KEY,
      bots: [7, 8],
      value: "exa-123",
    });
    expect(await screen.findByText(t("security.search.set"))).toBeTruthy();
  });

  it("shows_a_saved_key_and_gives_it_to_the_bots_that_lack_it", async () => {
    const api = fakeApi({
      "GET /secrets": list([secret({ bots: [7] })]),
      "GET /bots": BOTS,
      "PUT /secrets/:id": { secret: secret({}) },
    });
    render(<SearchKeyCard />);
    expect(await screen.findByText(t("security.search.set"))).toBeTruthy();
    expect(
      screen.getByText(t("security.search.someBots", { n: 1 })),
    ).toBeTruthy();
    expect(screen.queryByLabelText(t("security.search.label"))).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("security.search.allBots") }),
    );
    await waitFor(() => expect(api.called("PUT /secrets/:id")).toHaveLength(1));
    expect(api.called("PUT /secrets/:id")[0].body).toEqual({ bots: [7, 8] });
  });

  it("replaces_the_key_and_can_cancel", async () => {
    const api = fakeApi({
      "GET /secrets": list([secret({})]),
      "GET /bots": BOTS,
      "PUT /secrets/:id": { secret: secret({}) },
    });
    render(<SearchKeyCard />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("security.search.change") }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    fireEvent.click(
      screen.getByRole("button", { name: t("security.search.change") }),
    );
    fireEvent.change(screen.getByLabelText(t("security.search.label")), {
      target: { value: "exa-new" },
    });
    fireEvent.click(screen.getByRole("button", { name: t("common.save") }));
    await waitFor(() => expect(api.called("PUT /secrets/:id")).toHaveLength(1));
    expect(api.called("PUT /secrets/:id")[0].body).toEqual({
      value: "exa-new",
      bots: [7, 8],
    });
  });
});

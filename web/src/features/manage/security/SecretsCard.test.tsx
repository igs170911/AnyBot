import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import type { Secret } from "../../../lib/secretsApi";
import "../../../ui/select.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { SecretsCard } from "./SecretsCard";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

/** Open the ⋯ menu of the row titled `row` and click its item `item`. */
async function viaMenu(row: string, item: string) {
  const line = (await screen.findByText(row)).closest(".ui-list-row");
  fireEvent.click(
    within(line as HTMLElement).getByRole("button", { name: t("common.more") }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
}

const base = {
  env_name: null,
  hint: "",
  meta: {},
  bots: [],
  created_ms: new Date(2026, 0, 5, 12).getTime(),
  updated_ms: 0,
  last_used: null,
  used_by: [],
};
const CMD: Secret = {
  ...base,
  id: 1,
  kind: "command_key",
  name: "github",
  env_name: "GITHUB_TOKEN",
  bots: [7],
  hint: "ci token",
  last_used: {
    at_ms: Date.now() - 5 * 60_000,
    by: "Ann",
    purpose: "gh pr list",
  },
};
const LOGIN: Secret = {
  ...base,
  id: 2,
  kind: "login",
  name: "shop",
  meta: { username: "joe", sites: ["https://shop.example"] },
};
const CARD: Secret = {
  ...base,
  id: 3,
  kind: "card",
  name: "visa",
  meta: { brand: "visa", last4: "4242", expiry: "12/29" },
  used_by: ["bot:Ann"],
};
const BOTS = {
  bots: [
    { id: 7, name: "Ann", kind: "bot", members: [] },
    { id: 8, name: "Group", kind: "group", members: [7] },
  ],
};

function setup(secrets: Secret[] = [CMD, LOGIN, CARD], extra = {}) {
  const onList = vi.fn();
  const api = fakeApi({
    "GET /secrets": { secrets, locked: null, recovery_acknowledged: true },
    "GET /bots": BOTS,
    ...extra,
  });
  render(<SecretsCard onList={onList} />);
  return { api, onList };
}

describe("SecretsCard list", () => {
  // FR-sec-22
  it("rows_show_summary_usage_and_never_the_value", async () => {
    const { onList } = setup();
    expect(await screen.findByText("github")).toBeTruthy();
    expect(screen.getByText(/GITHUB_TOKEN/)).toBeTruthy();
    expect(screen.getByText(/joe/)).toBeTruthy();
    expect(screen.getByText(/Visa •••• 4242/)).toBeTruthy();
    expect(screen.getAllByText(/Ann/).length).toBeGreaterThan(1);
    expect(screen.getByText(/gh pr list/)).toBeTruthy();
    expect(screen.getAllByText(/2026\/01\/05/)).toHaveLength(3);
    expect(onList).toHaveBeenCalledWith(
      expect.objectContaining({ locked: null }),
    );
    const visa = (await screen.findByText("visa")).closest(".ui-list-row");
    fireEvent.click(
      within(visa as HTMLElement).getByRole("button", {
        name: t("common.more"),
      }),
    );
    expect(
      (
        screen.getByRole("menuitem", {
          name: t("security.row.deleteName", { name: "visa" }),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });

  // FR-sec-19
  it("tabs_and_search_narrow_the_list_and_say_when_nothing_matches", async () => {
    setup();
    await screen.findByText("github");
    fireEvent.click(screen.getByLabelText(t("security.tabs.login")));
    expect(screen.queryByText("github")).toBeNull();
    expect(screen.getByText("shop")).toBeTruthy();
    fireEvent.click(screen.getByLabelText(t("security.tabs.all")));
    fireEvent.change(screen.getByLabelText(t("security.card.search")), {
      target: { value: "zzz" },
    });
    expect(screen.getByText(t("security.card.noMatch"))).toBeTruthy();
  });

  it("an_empty_store_and_a_failed_load_are_reported", async () => {
    const { api } = setup([]);
    expect(await screen.findByText(t("security.card.none"))).toBeTruthy();
    cleanup();
    api.on("GET /secrets", () => reply(500, {}));
    render(<SecretsCard onList={vi.fn()} />);
    expect(await screen.findByText(t("security.card.loadFailed"))).toBeTruthy();
  });
});

describe("SecretsCard actions", () => {
  it("delete_asks_then_removes_and_reloads", async () => {
    const { api } = setup(undefined, { "DELETE /secrets/:id": null });
    await viaMenu("github", t("security.row.deleteName", { name: "github" }));
    fireEvent.click(
      screen.getByRole("button", { name: t("security.del.cancel") }),
    );
    expect(api.called("DELETE /secrets/:id")).toHaveLength(0);
    await viaMenu("github", t("security.row.deleteName", { name: "github" }));
    fireEvent.click(
      screen.getByRole("button", { name: t("security.del.delete") }),
    );
    await waitFor(() =>
      expect(api.called("DELETE /secrets/:id")[0]?.path).toBe("/secrets/1"),
    );
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  });

  it("reveal_needs_the_password_and_shows_the_values_with_a_code", async () => {
    const { api } = setup(undefined, {
      "POST /secrets/:id/reveal": () => ({
        value: {
          username: "joe",
          password: "hunter2",
          sites: ["a.com", "b.com"],
        },
        totp_code: "123456",
        totp_left: 12,
      }),
    });
    await viaMenu("shop", t("security.row.revealName", { name: "shop" }));
    const show = screen.getByRole("button", {
      name: t("security.reveal.show"),
    }) as HTMLButtonElement;
    expect(show.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
      target: { value: "pw" },
    });
    fireEvent.click(show);
    expect(await screen.findByText("hunter2")).toBeTruthy();
    expect(api.called("POST /secrets/:id/reveal")[0].body).toEqual({
      password: "pw",
    });
    expect(screen.getByText("a.com, b.com")).toBeTruthy();
    expect(screen.getByText("123456")).toBeTruthy();
    expect(
      screen.getByText(t("security.reveal.codeLeft", { n: 12 })),
    ).toBeTruthy();
  });

  it("a_wrong_password_shows_the_error_and_a_plain_value_shows_one_row", async () => {
    const { api } = setup(undefined, {
      "POST /secrets/:id/reveal": () => reply(403, { error: "wrong password" }),
    });
    await viaMenu("github", t("security.row.revealName", { name: "github" }));
    fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
      target: { value: "bad" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.reveal.show") }),
    );
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    api.on("POST /secrets/:id/reveal", {
      value: "ghp_x",
      totp_code: null,
      totp_left: null,
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("security.reveal.show") }),
    );
    expect(await screen.findByText("ghp_x")).toBeTruthy();
    expect(screen.queryByText(t("security.reveal.code"))).toBeNull();
  });

  it("revealed_values_disappear_after_a_minute", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      setup(undefined, {
        "POST /secrets/:id/reveal": {
          value: "v",
          totp_code: null,
          totp_left: null,
        },
      });
      await viaMenu("github", t("security.row.revealName", { name: "github" }));
      fireEvent.change(screen.getByLabelText(t("security.recovery.password")), {
        target: { value: "pw" },
      });
      fireEvent.click(
        screen.getByRole("button", { name: t("security.reveal.show") }),
      );
      await screen.findByText("v");
      await act(async () => {
        await vi.advanceTimersByTimeAsync(60_001);
      });
      expect(screen.queryByRole("dialog")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("import_previews_lines_then_commits_only_when_something_is_ready", async () => {
    const rows = [
      {
        line: 2,
        name: "a",
        site: "a.com",
        username: "u",
        status: "ok",
        code: "",
      },
      {
        line: 3,
        name: "b",
        site: "b.com",
        username: "",
        status: "exists",
        code: "",
      },
      {
        line: 4,
        name: "c",
        site: "",
        username: "",
        status: "error",
        code: "bad_csv",
      },
    ];
    const { api } = setup(undefined, {
      "POST /secrets/import": (b: unknown) => ({
        rows,
        imported: (b as { commit: boolean }).commit ? 1 : 0,
      }),
    });
    fireEvent.click(
      await screen.findByRole("button", { name: t("security.card.import") }),
    );
    const run = screen.getByRole("button", {
      name: t("security.import.run", { n: 0 }),
    }) as HTMLButtonElement;
    expect(run.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText(t("security.import.file")), {
      target: { files: [new File(["name,url\na,a.com"], "p.csv")] },
    });
    expect(await screen.findByText(t("security.import.ok"))).toBeTruthy();
    expect(screen.getByText(t("security.import.exists"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("security.import.run", { n: 1 }) }),
    );
    await waitFor(() =>
      expect(api.called("POST /secrets/import").map((c) => c.body)).toEqual([
        { csv: "name,url\na,a.com", commit: false },
        { csv: "name,url\na,a.com", commit: true },
      ]),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("an_unreadable_csv_shows_the_server_message", async () => {
    setup(undefined, {
      "POST /secrets/import": () => reply(400, { error: "not csv" }),
    });
    fireEvent.click(
      await screen.findByRole("button", { name: t("security.card.import") }),
    );
    fireEvent.change(screen.getByLabelText(t("security.import.file")), {
      target: { files: [new File(["x"], "p.csv")] },
    });
    const dlg = within(screen.getByRole("dialog"));
    expect(await dlg.findByRole("alert")).toBeTruthy();
    fireEvent.click(dlg.getByRole("button", { name: t("common.cancel") }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

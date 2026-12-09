import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { McpDialog } from "./McpDialog";
import { bot, server, stubBrowser } from "./mcp.testutil";

beforeEach(() => stubBrowser(vi));
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const bots = [bot(7, "Ann"), bot(8, "Bob")];
const type = (label: string, value: string, at = 0) =>
  fireEvent.change(screen.getAllByLabelText(label)[at], {
    target: { value },
  });

describe("McpDialog", () => {
  it("shows_the_command_fields_for_a_command_and_the_address_fields_for_a_url", () => {
    fakeApi();
    render(
      <McpDialog
        server={null}
        bots={bots}
        onClose={() => {}}
        onSaved={() => {}}
      />,
    );
    expect(screen.getByLabelText(t("mcp.dialog.command"))).toBeTruthy();
    expect(screen.getByLabelText(t("mcp.dialog.args"))).toBeTruthy();
    expect(screen.queryByLabelText(t("mcp.dialog.url"))).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: t("mcp.http") }));
    expect(screen.getByLabelText(t("mcp.dialog.url"))).toBeTruthy();
    expect(screen.queryByLabelText(t("mcp.dialog.command"))).toBeNull();
    expect(screen.getByText(t("mcp.dialog.headers"))).toBeTruthy();
  });

  it("saves_only_when_the_name_and_the_way_in_are_filled", () => {
    fakeApi();
    render(
      <McpDialog
        server={null}
        bots={bots}
        onClose={() => {}}
        onSaved={() => {}}
      />,
    );
    const save = screen.getByRole("button", { name: t("mcp.dialog.save") });
    expect((save as HTMLButtonElement).disabled).toBe(true);
    type(t("mcp.dialog.name"), "git");
    type(t("mcp.dialog.command"), "npx");
    expect((save as HTMLButtonElement).disabled).toBe(false);
  });

  it("a_secret_row_is_stored_in_the_vault_and_the_server_keeps_only_its_id", async () => {
    const onSaved = vi.fn();
    const api = fakeApi({
      "POST /secrets": { secret: { id: 42 } },
      "POST /mcp": server(9, "git"),
    });
    render(
      <McpDialog
        server={null}
        bots={bots}
        onClose={() => {}}
        onSaved={onSaved}
      />,
    );
    type(t("mcp.dialog.name"), "git");
    type(t("mcp.dialog.command"), "npx");
    type(t("mcp.dialog.args"), "-y\npkg");
    fireEvent.click(
      screen.getByRole("button", { name: t("mcp.dialog.addRow") }),
    );
    type(t("mcp.dialog.key"), "TOKEN");
    type(t("mcp.dialog.value"), "hunter2");
    fireEvent.click(screen.getByRole("switch", { name: /TOKEN/ }));
    fireEvent.click(screen.getByRole("switch", { name: "Bob" }));
    fireEvent.click(screen.getByRole("button", { name: t("mcp.dialog.save") }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(9, "git"));
    const made = api.called("POST /secrets")[0].body as Record<string, unknown>;
    expect(made).toMatchObject({ kind: "service_key", value: "hunter2" });
    expect(api.called("POST /mcp")[0].body).toMatchObject({
      name: "git",
      transport: "stdio",
      command: "npx",
      args: ["-y", "pkg"],
      env: { TOKEN: { secret: 42 } },
      bots: [8],
    });
  });

  it("editing_shows_a_stored_secret_as_saved_never_its_value_and_keeps_it", async () => {
    const onSaved = vi.fn();
    const s = server(3, "git", {
      env: { TOKEN: { secret: 5 }, MODE: "fast" },
      bots: [7],
    });
    const api = fakeApi({
      "PATCH /mcp/:id": s,
      "PUT /mcp/:id/bots": { bots: [7, 8] },
    });
    render(
      <McpDialog server={s} bots={bots} onClose={() => {}} onSaved={onSaved} />,
    );
    expect(screen.getByText(t("mcp.dialog.stored"))).toBeTruthy();
    expect(screen.getByDisplayValue("fast")).toBeTruthy();
    fireEvent.click(screen.getByRole("switch", { name: "Bob" }));
    fireEvent.click(screen.getByRole("button", { name: t("mcp.dialog.save") }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(3, "git"));
    expect(api.called("POST /secrets")).toHaveLength(0);
    expect(api.called("PATCH /mcp/:id")[0].body).toMatchObject({
      env: { TOKEN: { secret: 5 }, MODE: "fast" },
    });
    expect(api.called("PUT /mcp/:id/bots")[0].body).toEqual([7, 8]);
  });

  it("replacing_a_stored_secret_stores_the_new_one_and_drops_the_old", async () => {
    const onSaved = vi.fn();
    const s = server(3, "git", { env: { TOKEN: { secret: 5 } } });
    const api = fakeApi({
      "POST /secrets": { secret: { id: 6 } },
      "PATCH /mcp/:id": s,
      "PUT /mcp/:id/bots": { bots: [] },
      "DELETE /secrets/:id": null,
    });
    render(
      <McpDialog server={s} bots={bots} onClose={() => {}} onSaved={onSaved} />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("mcp.dialog.replace") }),
    );
    const row = screen
      .getByLabelText(t("mcp.dialog.value"))
      .closest(".mcp-pair");
    fireEvent.change(
      within(row as HTMLElement).getByLabelText(t("mcp.dialog.value")),
      {
        target: { value: "new-value" },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: t("mcp.dialog.save") }));
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("PATCH /mcp/:id")[0].body).toMatchObject({
      env: { TOKEN: { secret: 6 } },
    });
    expect(api.called("DELETE /secrets/:id")[0].path).toBe("/secrets/5");
  });
});

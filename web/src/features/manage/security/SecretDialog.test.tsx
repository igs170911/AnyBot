import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import type { Bot } from "../../../lib/api";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import type { Secret } from "../../../lib/secretsApi";
import { resetToasts } from "../../../ui/toastStore";
import { SecretDialog } from "./SecretDialog";

afterEach(() => {
  cleanup();
  resetToasts();
});

const bot = (id: number, name: string, kind: "bot" | "group" = "bot") =>
  ({ id, name, kind, members: [] }) as unknown as Bot;
const BOTS = [bot(1, "Ann"), bot(2, "Ben"), bot(3, "Team", "group")];

function open(secret: Secret | null = null) {
  const onSaved = vi.fn();
  const onClose = vi.fn();
  const api = fakeApi({
    "POST /secrets": { secret: {} },
    "PUT /secrets/:id": { secret: {} },
  });
  render(
    <SecretDialog
      secret={secret}
      bots={BOTS}
      onClose={onClose}
      onSaved={onSaved}
    />,
  );
  return { api, onSaved, onClose };
}
const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
const kind = (k: string) =>
  fireEvent.click(screen.getByLabelText(t(`security.kind.${k}` as never)));
const addBtn = () =>
  screen.getByRole("button", {
    name: t("security.dialog.addBtn"),
  }) as HTMLButtonElement;

describe("SecretDialog add", () => {
  it("a_command_key_needs_a_valid_variable_then_posts_value_and_bots", async () => {
    const { api, onSaved } = open();
    type(t("security.dialog.name"), "github");
    expect(addBtn().disabled).toBe(true);
    type(t("security.dialog.variable"), "1bad");
    expect(screen.getByText(t("security.problem.envName"))).toBeTruthy();
    type(t("security.dialog.variable"), "GITHUB_TOKEN");
    type(t("security.dialog.value"), "tok");
    expect(screen.queryByLabelText("Team")).toBeNull();
    fireEvent.click(screen.getByLabelText("Ben"));
    fireEvent.click(screen.getByLabelText("Ann"));
    fireEvent.click(screen.getByLabelText("Ben"));
    fireEvent.click(addBtn());
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("POST /secrets")[0].body).toEqual({
      kind: "command_key",
      bots: [1],
      name: "github",
      hint: "",
      env_name: "GITHUB_TOKEN",
      value: "tok",
    });
  });

  // FR-sec-20
  it("over_http_the_dialog_suggests_https", () => {
    expect(location.protocol).toBe("http:");
    open();
    expect(screen.getByText(t("security.dialog.insecure"))).toBeTruthy();
  });

  it("show_and_hide_toggles_the_value_field_type", () => {
    open();
    const value = screen.getByLabelText(
      t("security.dialog.value"),
    ) as HTMLInputElement;
    expect(value.type).toBe("password");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.dialog.show") }),
    );
    expect(value.type).toBe("text");
  });

  it("a_name_with_braces_is_refused", () => {
    open();
    type(t("security.dialog.name"), "a{b}");
    expect(screen.getByText(t("security.problem.nameBraces"))).toBeTruthy();
  });

  it("a_service_key_sends_only_name_hint_and_value", async () => {
    const { api, onSaved } = open();
    kind("service_key");
    type(t("security.dialog.name"), "openai");
    type(t("security.dialog.value"), "sk");
    type(t("security.dialog.hint"), " prod ");
    fireEvent.click(addBtn());
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("POST /secrets")[0].body).toEqual({
      kind: "service_key",
      bots: [],
      name: "openai",
      hint: "prod",
      value: "sk",
    });
  });

  it("a_login_collects_sites_and_can_add_and_remove_them", async () => {
    const { api, onSaved } = open();
    kind("login");
    type(t("security.dialog.name"), "shop");
    expect(addBtn().disabled).toBe(true);
    type(t("security.login.siteN", { n: 1 }), "https://a.com");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.login.addSite") }),
    );
    type(t("security.login.siteN", { n: 2 }), "https://b.com");
    fireEvent.click(
      screen.getByLabelText(t("security.login.removeSite", { n: 1 })),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("security.login.addSite") }),
    );
    type(t("security.login.siteN", { n: 2 }), "  ");
    type(t("security.login.username"), " joe ");
    type(t("security.login.password"), "pw");
    type(t("security.login.totp"), "JBSWY3DP");
    fireEvent.click(addBtn());
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("POST /secrets")[0].body).toMatchObject({
      kind: "login",
      fields: {
        sites: ["https://b.com"],
        username: "joe",
        password: "pw",
        totp: "JBSWY3DP",
      },
    });
  });

  it("a_card_is_checked_for_number_expiry_and_cvv_before_it_can_be_added", async () => {
    const { api, onSaved } = open();
    kind("card");
    type(t("security.dialog.name"), "visa");
    type(t("security.card.number"), "4242 4242 4242 4241");
    expect(screen.getByText(t("security.problem.cardLuhn"))).toBeTruthy();
    type(t("security.card.number"), "12");
    expect(screen.getByText(t("security.problem.cardNumber"))).toBeTruthy();
    type(t("security.card.number"), "4242 4242 4242 4242");
    expect(screen.getByText(t("security.problem.cardExpiry"))).toBeTruthy();
    type(t("security.card.expiry"), "12/2029");
    type(t("security.card.cvv"), "12");
    expect(screen.getByText(t("security.problem.cardCvv"))).toBeTruthy();
    type(t("security.card.cvv"), "123");
    type(t("security.card.holder"), "J Doe");
    fireEvent.click(addBtn());
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("POST /secrets")[0].body).toMatchObject({
      kind: "card",
      fields: {
        number: "4242424242424242",
        expiry: "12/2029",
        cvv: "123",
        holder: "J Doe",
      },
    });
  });

  it("a_contact_needs_something_and_a_plausible_email_and_phone", async () => {
    const { api, onSaved } = open();
    kind("contact");
    type(t("security.dialog.name"), "mum");
    expect(screen.getByText(t("security.problem.contactEmpty"))).toBeTruthy();
    type(t("security.contact.email"), "nope");
    expect(screen.getByText(t("security.problem.contactEmail"))).toBeTruthy();
    type(t("security.contact.email"), "m@x.org");
    type(t("security.contact.phone"), "abc");
    expect(screen.getByText(t("security.problem.phone"))).toBeTruthy();
    type(t("security.contact.phone"), "+886 2 1234");
    type(t("security.contact.name"), "Mum");
    type(t("security.contact.address"), "Taipei");
    fireEvent.click(addBtn());
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("POST /secrets")[0].body).toMatchObject({
      kind: "contact",
      fields: {
        name: "Mum",
        address: "Taipei",
        phone: "+886 2 1234",
        email: "m@x.org",
      },
    });
  });

  it("a_rejected_save_keeps_the_dialog_open", async () => {
    const { api, onSaved } = open();
    api.on("POST /secrets", () => reply(409, { error: "dup" }));
    type(t("security.dialog.name"), "x");
    type(t("security.dialog.variable"), "X");
    type(t("security.dialog.value"), "v");
    fireEvent.click(addBtn());
    await waitFor(() => expect(addBtn().disabled).toBe(false));
    expect(onSaved).not.toHaveBeenCalled();
  });

  it("close_button_calls_onClose", () => {
    const { onClose } = open();
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(onClose).toHaveBeenCalled();
  });
});

describe("SecretDialog edit", () => {
  const base: Secret = {
    id: 5,
    kind: "login",
    name: "shop",
    env_name: null,
    hint: "old",
    meta: { username: "joe", sites: ["https://a.com"] },
    bots: [],
    created_ms: 0,
    updated_ms: 0,
    last_used: null,
    used_by: [],
  };

  it("editing_a_login_sends_only_what_was_typed", async () => {
    const { api, onSaved } = open(base);
    expect(
      (screen.getByLabelText(t("security.dialog.name")) as HTMLInputElement)
        .value,
    ).toBe("shop");
    expect(screen.queryByLabelText(t("security.dialog.kind"))).toBeNull();
    type(t("security.dialog.hint"), "new");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.dialog.save") }),
    );
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("PUT /secrets/:id")[0].path).toBe("/secrets/5");
    expect(api.called("PUT /secrets/:id")[0].body).toEqual({
      name: "shop",
      hint: "new",
      fields: { sites: ["https://a.com"], username: "joe" },
    });
  });

  it("editing_a_card_locks_the_number_and_never_sends_it", async () => {
    const { api, onSaved } = open({
      ...base,
      kind: "card",
      meta: { brand: "visa", last4: "4242", expiry: "12/29" },
    });
    const number = screen.getByLabelText(
      t("security.card.number"),
    ) as HTMLInputElement;
    expect(number.disabled).toBe(true);
    expect(number.value).toBe("Visa •••• 4242");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.dialog.save") }),
    );
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("PUT /secrets/:id")[0].body).toMatchObject({
      fields: { expiry: "12/29" },
    });
    expect(
      JSON.stringify(api.called("PUT /secrets/:id")[0].body),
    ).not.toContain("number");
  });

  it("editing_a_command_key_keeps_its_variable_and_bots", async () => {
    const { api, onSaved } = open({
      ...base,
      kind: "command_key",
      name: "gh",
      env_name: "GH",
      bots: [2],
    });
    expect(
      screen.getByRole("switch", { name: "Ben" }).getAttribute("aria-checked"),
    ).toBe("true");
    fireEvent.click(
      screen.getByRole("button", { name: t("security.dialog.save") }),
    );
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    expect(api.called("PUT /secrets/:id")[0].body).toEqual({
      name: "gh",
      hint: "old",
      env_name: "GH",
      bots: [2],
    });
  });
});

import { describe, expect, it } from "vitest";
import {
  brandLabel,
  type FieldDrafts,
  fieldsBody,
  fieldsProblem,
  luhn,
  MAX_SITES,
  newSite,
  normalizeExpiry,
  startFields,
} from "./fields";

function drafts(): FieldDrafts {
  return startFields(null);
}

describe("card checks", () => {
  it("luhn_accepts_real_numbers_and_refuses_typos", () => {
    expect(luhn("4242424242424242")).toBe(true);
    expect(luhn("378282246310005")).toBe(true);
    expect(luhn("4242424242424241")).toBe(false);
    expect(luhn("")).toBe(false);
    expect(luhn("42 42")).toBe(false);
  });

  it("expiry_is_normalised_to_month_slash_year", () => {
    expect(normalizeExpiry("12/29")).toBe("12/29");
    expect(normalizeExpiry("1/2029")).toBeNull();
    expect(normalizeExpiry("12/2029")).toBe("12/29");
    expect(normalizeExpiry("1229")).toBe("12/29");
    expect(normalizeExpiry("13/29")).toBeNull();
    expect(normalizeExpiry("12")).toBeNull();
  });

  it("brands_have_names_and_unknown_is_a_plain_card", () => {
    expect(brandLabel("visa")).toBe("Visa");
    expect(brandLabel("amex")).toBe("American Express");
    expect(brandLabel("card")).not.toBe("");
    expect(brandLabel(undefined)).not.toBe("");
  });
});

describe("fieldsProblem", () => {
  it("login_needs_a_password_and_at_most_ten_sites", () => {
    const f = drafts();
    expect(fieldsProblem("login", f, false)).not.toBe("");
    f.login.password = "pw";
    expect(fieldsProblem("login", f, false)).toBe("");
    f.login.sites = Array.from({ length: MAX_SITES + 1 }, () =>
      newSite("https://a.com"),
    );
    expect(fieldsProblem("login", f, false)).not.toBe("");
    // editing keeps the stored password when none is typed
    f.login.sites = [newSite()];
    f.login.password = "";
    expect(fieldsProblem("login", f, true)).toBe("");
  });

  it("card_number_must_pass_luhn_but_is_not_asked_when_editing", () => {
    const f = drafts();
    f.card.expiry = "12/29";
    f.card.number = "4242 4242 4242 4241";
    expect(fieldsProblem("card", f, false)).not.toBe("");
    f.card.number = "4242 4242 4242 4242";
    expect(fieldsProblem("card", f, false)).toBe("");
    f.card.number = "";
    expect(fieldsProblem("card", f, true)).toBe("");
    f.card.cvv = "12";
    expect(fieldsProblem("card", f, true)).not.toBe("");
  });

  it("contact_needs_one_field_a_real_email_and_a_phone_of_digits", () => {
    const f = drafts();
    expect(fieldsProblem("contact", f, false)).not.toBe("");
    f.contact.email = "nope";
    expect(fieldsProblem("contact", f, false)).not.toBe("");
    f.contact.email = "a@b.c";
    f.contact.phone = "call me";
    expect(fieldsProblem("contact", f, false)).not.toBe("");
    f.contact.phone = "+886 912-345-678";
    expect(fieldsProblem("contact", f, false)).toBe("");
  });
});

describe("fieldsBody", () => {
  it("a_new_login_sends_everything_and_an_edit_only_what_was_typed", () => {
    const f = drafts();
    f.login.sites = [newSite(" https://a.com "), newSite("")];
    f.login.username = "me";
    f.login.password = "pw";
    expect(fieldsBody("login", f, false)).toEqual({
      sites: ["https://a.com"],
      username: "me",
      password: "pw",
      totp: "",
    });
    f.login.password = "";
    expect(fieldsBody("login", f, true)).toEqual({
      sites: ["https://a.com"],
      username: "me",
    });
  });

  it("a_card_edit_never_sends_the_number", () => {
    const f = drafts();
    f.card = {
      number: "4242 4242 4242 4242",
      expiry: "12/29",
      cvv: "",
      holder: "A B",
      billing: "",
    };
    expect(fieldsBody("card", f, false)).toMatchObject({
      number: "4242424242424242",
    });
    const edit = fieldsBody("card", f, true);
    expect(edit).not.toHaveProperty("number");
    expect(edit).toEqual({ expiry: "12/29", holder: "A B" });
  });
});

import { t } from "../../../i18n";
import type { Secret, SecretKind } from "../../../lib/secretsApi";

/** The kinds made of several fields. */
export type FieldKind = "login" | "card" | "contact";

/** One website row; the key lets React keep the row when another is removed. */
export type SiteDraft = { key: number; url: string };
let siteKey = 0;
export const newSite = (url = ""): SiteDraft => ({ key: ++siteKey, url });

export type LoginDraft = {
  sites: SiteDraft[];
  username: string;
  password: string;
  totp: string;
};
export type CardDraft = {
  number: string;
  expiry: string;
  cvv: string;
  holder: string;
  billing: string;
};
export type ContactDraft = {
  name: string;
  address: string;
  phone: string;
  email: string;
};
export type FieldDrafts = {
  login: LoginDraft;
  card: CardDraft;
  contact: ContactDraft;
};

/** Most websites a login may list. */
export const MAX_SITES = 10;

export const isFieldKind = (k: SecretKind): k is FieldKind =>
  k === "login" || k === "card" || k === "contact";

/** Empty forms, with the parts a list shows filled in when editing. */
export function startFields(s: Secret | null): FieldDrafts {
  return {
    login: {
      sites: s?.meta.sites?.length
        ? s.meta.sites.map((u) => newSite(u))
        : [newSite()],
      username: s?.meta.username ?? "",
      password: "",
      totp: "",
    },
    card: {
      number: "",
      expiry: s?.meta.expiry ?? "",
      cvv: "",
      holder: "",
      billing: "",
    },
    contact: { name: "", address: "", phone: "", email: "" },
  };
}

/** Whether `digits` passes the Luhn check (the same rule the server applies). */
export function luhn(digits: string): boolean {
  if (!/^\d+$/.test(digits)) return false;
  let sum = 0;
  [...digits].reverse().forEach((c, i) => {
    let d = Number(c);
    if (i % 2 === 1) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    sum += d;
  });
  return sum % 10 === 0;
}

/** `MM/YY` from what was typed (`12/29`, `12/2029`, `1229`), or null. */
export function normalizeExpiry(text: string): string | null {
  const digits = text.replace(/\D/g, "");
  if (digits.length !== 4 && digits.length !== 6) return null;
  const month = Number(digits.slice(0, 2));
  if (month < 1 || month > 12) return null;
  return `${digits.slice(0, 2)}/${digits.slice(-2)}`;
}

const BRANDS: Record<string, string> = {
  visa: "Visa",
  mastercard: "Mastercard",
  amex: "American Express",
  discover: "Discover",
  jcb: "JCB",
  unionpay: "UnionPay",
  diners: "Diners Club",
};

/** The card network's name; a card of no known network is just 「卡片」. */
export function brandLabel(brand: string | undefined): string {
  return (brand && BRANDS[brand]) || t("security.kind.card");
}

const compact = (s: string) => s.replace(/[\s-]/g, "");

function loginProblem(d: LoginDraft, editing: boolean): string {
  const sites = d.sites.map((s) => s.url.trim()).filter(Boolean);
  if (sites.length > MAX_SITES) return t("security.problem.sitesMany");
  if (!editing && !d.password) return t("security.problem.password");
  return "";
}

function cardProblem(d: CardDraft, editing: boolean): string {
  if (!editing) {
    const n = compact(d.number);
    if (!/^\d{12,19}$/.test(n)) return t("security.problem.cardNumber");
    if (!luhn(n)) return t("security.problem.cardLuhn");
  }
  if (!normalizeExpiry(d.expiry)) return t("security.problem.cardExpiry");
  if (d.cvv && !/^\d{3,4}$/.test(d.cvv)) return t("security.problem.cardCvv");
  return "";
}

function contactProblem(d: ContactDraft): string {
  const all = [d.name, d.address, d.phone, d.email].map((x) => x.trim());
  if (all.every((x) => !x)) return t("security.problem.contactEmpty");
  if (d.email.trim() && !d.email.includes("@"))
    return t("security.problem.contactEmail");
  if (!/^[\d+\-()\s#*]*$/.test(d.phone)) return t("security.problem.phone");
  return "";
}

/** What is wrong with the fields of a login, card or contact, or "". */
export function fieldsProblem(
  kind: FieldKind,
  f: FieldDrafts,
  editing: boolean,
): string {
  if (kind === "login") return loginProblem(f.login, editing);
  if (kind === "card") return cardProblem(f.card, editing);
  return contactProblem(f.contact);
}

/**
 * What to send. A new secret sends every field; an edit sends the ones that
 * were typed (a blank value means "keep it") and never a card's number.
 */
export function fieldsBody(
  kind: FieldKind,
  f: FieldDrafts,
  editing: boolean,
): Record<string, unknown> {
  const typed = (o: Record<string, string>) =>
    Object.fromEntries(
      Object.entries(o).filter(([, v]) => !editing || v.trim() !== ""),
    );
  if (kind === "login") {
    const { sites, username, password, totp } = f.login;
    return {
      sites: sites.map((s) => s.url.trim()).filter(Boolean),
      username: username.trim(),
      ...typed({ password, totp }),
    };
  }
  if (kind === "card") {
    const { number, expiry, cvv, holder, billing } = f.card;
    return {
      ...(editing ? {} : { number: compact(number) }),
      expiry,
      ...typed({ cvv, holder, billing }),
    };
  }
  return typed({ ...f.contact });
}

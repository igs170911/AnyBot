import { Plus, X } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { TextField } from "../../../ui/TextField";
import {
  type CardDraft,
  type ContactDraft,
  type LoginDraft,
  MAX_SITES,
  newSite,
} from "./fields";

/** A text field of the secret dialog. */
function Field({
  label,
  value,
  onChange,
  type = "text",
  placeholder,
  mono = false,
  disabled = false,
  autoComplete = "off",
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  type?: string;
  placeholder?: string;
  mono?: boolean;
  disabled?: boolean;
  autoComplete?: string;
}) {
  return (
    <FieldRow label={label} stacked>
      <TextField
        aria-label={label}
        className={mono ? "mono" : undefined}
        type={type}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        autoComplete={autoComplete}
        onChange={(e) => onChange(e.target.value)}
      />
    </FieldRow>
  );
}

/** A password-like field with its own 顯示／隱藏 button. */
function Hidden({
  label,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
}) {
  const [shown, setShown] = useState(false);
  return (
    <FieldRow label={label} stacked>
      <TextField
        aria-label={label}
        className="mono"
        type={shown ? "text" : "password"}
        autoComplete="off"
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
      />
      <Button size="sm" onClick={() => setShown(!shown)}>
        {shown ? t("security.dialog.hide") : t("security.dialog.show")}
      </Button>
    </FieldRow>
  );
}

/** Websites (up to 10), user name, password and the optional two-step key. */
export function LoginForm({
  d,
  set,
  editing,
}: {
  d: LoginDraft;
  set: (p: Partial<LoginDraft>) => void;
  editing: boolean;
}) {
  useT();
  const keep = editing ? t("security.dialog.valueKeep") : undefined;
  const setSite = (i: number, v: string) =>
    set({ sites: d.sites.map((s, j) => (j === i ? { ...s, url: v } : s)) });
  return (
    <>
      <fieldset className="secret-sites">
        <legend>{t("security.login.sites")}</legend>
        {d.sites.map((site, i) => (
          <div className="secret-site" key={site.key}>
            <TextField
              aria-label={t("security.login.siteN", { n: i + 1 })}
              value={site.url}
              placeholder="https://example.com"
              onChange={(e) => setSite(i, e.target.value)}
            />
            {d.sites.length > 1 && (
              <IconButton
                icon={X}
                label={t("security.login.removeSite", { n: i + 1 })}
                onClick={() =>
                  set({ sites: d.sites.filter((_, j) => j !== i) })
                }
              />
            )}
          </div>
        ))}
        {d.sites.length < MAX_SITES && (
          <Button
            size="sm"
            onClick={() => set({ sites: [...d.sites, newSite()] })}
          >
            <Plus size={16} />
            {t("security.login.addSite")}
          </Button>
        )}
      </fieldset>
      <Field
        label={t("security.login.username")}
        value={d.username}
        onChange={(username) => set({ username })}
        autoComplete="off"
      />
      <Hidden
        label={t("security.login.password")}
        value={d.password}
        placeholder={keep}
        onChange={(password) => set({ password })}
      />
      <Hidden
        label={t("security.login.totp")}
        value={d.totp}
        placeholder={keep ?? t("security.login.totpPlaceholder")}
        onChange={(totp) => set({ totp })}
      />
    </>
  );
}

/** Number (locked once saved), expiry, security code, holder and billing address. */
export function CardForm({
  d,
  set,
  editing,
  locked,
}: {
  d: CardDraft;
  set: (p: Partial<CardDraft>) => void;
  editing: boolean;
  locked: string;
}) {
  useT();
  const keep = editing ? t("security.dialog.valueKeep") : undefined;
  return (
    <>
      {editing ? (
        <Field
          label={t("security.card.number")}
          value={locked}
          disabled
          mono
          onChange={() => undefined}
        />
      ) : (
        <Field
          label={t("security.card.number")}
          value={d.number}
          mono
          placeholder="4242 4242 4242 4242"
          autoComplete="off"
          onChange={(number) => set({ number })}
        />
      )}
      {editing && <p className="sub">{t("security.card.locked")}</p>}
      <Field
        label={t("security.card.expiry")}
        value={d.expiry}
        mono
        placeholder="MM/YY"
        onChange={(expiry) => set({ expiry })}
      />
      <Hidden
        label={t("security.card.cvv")}
        value={d.cvv}
        placeholder={keep}
        onChange={(cvv) => set({ cvv })}
      />
      <Field
        label={t("security.card.holder")}
        value={d.holder}
        placeholder={keep}
        onChange={(holder) => set({ holder })}
      />
      <Field
        label={t("security.card.billing")}
        value={d.billing}
        placeholder={keep}
        onChange={(billing) => set({ billing })}
      />
    </>
  );
}

/** Name, address, phone and email. */
export function ContactForm({
  d,
  set,
  editing,
}: {
  d: ContactDraft;
  set: (p: Partial<ContactDraft>) => void;
  editing: boolean;
}) {
  useT();
  const keep = editing ? t("security.dialog.valueKeep") : undefined;
  return (
    <>
      <Field
        label={t("security.contact.name")}
        value={d.name}
        placeholder={keep}
        onChange={(name) => set({ name })}
      />
      <Field
        label={t("security.contact.address")}
        value={d.address}
        placeholder={keep}
        onChange={(address) => set({ address })}
      />
      <Field
        label={t("security.contact.phone")}
        value={d.phone}
        type="tel"
        placeholder={keep}
        onChange={(phone) => set({ phone })}
      />
      <Field
        label={t("security.contact.email")}
        value={d.email}
        type="email"
        placeholder={keep}
        onChange={(email) => set({ email })}
      />
    </>
  );
}

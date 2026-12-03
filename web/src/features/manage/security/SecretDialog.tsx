import { TriangleAlert } from "lucide-react";
import { useState } from "react";
import { type Key, t, useT } from "../../../i18n";
import type { Bot } from "../../../lib/api";
import {
  type Secret,
  type SecretKind,
  secretsApi,
} from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Segmented } from "../../../ui/Segmented";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
import {
  brandLabel,
  type FieldDrafts,
  fieldsBody,
  isFieldKind,
  startFields,
} from "./fields";
import { CardForm, ContactForm, LoginForm } from "./KindForms";
import { type Draft, draftProblem, toggleBot } from "./secrets";

const ADD_KINDS: SecretKind[] = [
  "login",
  "card",
  "contact",
  "command_key",
  "service_key",
];

function startDraft(s: Secret | null): Draft {
  return {
    kind: s?.kind ?? "command_key",
    name: s?.name ?? "",
    env_name: s?.env_name ?? "",
    value: "",
    hint: s?.hint ?? "",
    bots: s?.bots ?? [],
  };
}

/** Add a secret, or edit one: the value is write-only, so editing starts empty. */
export function SecretDialog({
  secret,
  bots,
  onClose,
  onSaved,
}: {
  secret: Secret | null;
  bots: Bot[];
  onClose: () => void;
  onSaved: () => void;
}) {
  useT();
  const editing = secret !== null;
  const [d, setD] = useState<Draft>(() => startDraft(secret));
  const [f, setF] = useState<FieldDrafts>(() => startFields(secret));
  const [busy, setBusy] = useState(false);
  const [shown, setShown] = useState(false);
  const set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const setField = <K extends keyof FieldDrafts>(
    k: K,
    p: Partial<FieldDrafts[K]>,
  ) => setF((x) => ({ ...x, [k]: { ...x[k], ...p } }));
  const problem = draftProblem(d, editing, f);
  const insecure = location.protocol !== "https:";
  const forCommand = d.kind === "command_key";
  const fieldKind = isFieldKind(d.kind) ? d.kind : null;

  async function save() {
    setBusy(true);
    const body = {
      name: d.name.trim(),
      hint: d.hint.trim(),
      ...(forCommand ? { env_name: d.env_name, bots: d.bots } : {}),
      ...(fieldKind
        ? { fields: fieldsBody(fieldKind, f, editing) }
        : d.value
          ? { value: d.value }
          : {}),
    };
    const done = await saving(() =>
      secret
        ? secretsApi.change(secret.id, body)
        : secretsApi.add({ kind: d.kind, bots: [], ...body }),
    );
    setBusy(false);
    if (done) onSaved();
  }

  const title = editing ? t("security.dialog.edit") : t("security.dialog.add");
  return (
    <Dialog
      title={title}
      label={title}
      onClose={onClose}
      confirm={{
        label: editing
          ? t("security.dialog.save")
          : t("security.dialog.addBtn"),
        disabled: busy || problem !== "",
        onClick: () => void save(),
      }}
    >
      {!editing && (
        <Segmented
          label={t("security.dialog.kind")}
          value={d.kind}
          options={ADD_KINDS.map((k) => ({
            value: k,
            label: t(`security.kind.${k}` as Key),
          }))}
          onChange={(kind) => set({ kind })}
        />
      )}
      <FieldRow label={t("security.dialog.name")} stacked>
        <TextField
          aria-label={t("security.dialog.name")}
          value={d.name}
          placeholder="github"
          onChange={(e) => set({ name: e.target.value })}
        />
      </FieldRow>
      {forCommand && (
        <FieldRow label={t("security.dialog.variable")} stacked>
          <TextField
            aria-label={t("security.dialog.variable")}
            className="mono"
            value={d.env_name}
            placeholder="GITHUB_TOKEN"
            onChange={(e) => set({ env_name: e.target.value })}
          />
        </FieldRow>
      )}
      {d.kind === "login" && (
        <LoginForm
          d={f.login}
          editing={editing}
          set={(p) => setField("login", p)}
        />
      )}
      {d.kind === "card" && (
        <CardForm
          d={f.card}
          editing={editing}
          locked={`${brandLabel(secret?.meta.brand)} •••• ${secret?.meta.last4 ?? ""}`}
          set={(p) => setField("card", p)}
        />
      )}
      {d.kind === "contact" && (
        <ContactForm
          d={f.contact}
          editing={editing}
          set={(p) => setField("contact", p)}
        />
      )}
      {fieldKind === null && (
        <FieldRow label={t("security.dialog.value")} stacked>
          <TextField
            aria-label={t("security.dialog.value")}
            className="mono"
            type={shown ? "text" : "password"}
            autoComplete="off"
            value={d.value}
            placeholder={editing ? t("security.dialog.valueKeep") : ""}
            onChange={(e) => set({ value: e.target.value })}
          />
          <Button size="sm" onClick={() => setShown(!shown)}>
            {shown ? t("security.dialog.hide") : t("security.dialog.show")}
          </Button>
        </FieldRow>
      )}
      <FieldRow label={t("security.dialog.hint")} stacked>
        <TextField
          aria-label={t("security.dialog.hint")}
          value={d.hint}
          placeholder={t("security.dialog.hintPlaceholder")}
          onChange={(e) => set({ hint: e.target.value })}
        />
      </FieldRow>
      {forCommand && (
        <fieldset className="secret-bots">
          <legend>{t("security.dialog.botsCan")}</legend>
          {bots.length === 0 && (
            <p className="sub">{t("security.dialog.noBot")}</p>
          )}
          {bots
            .filter((b) => b.kind === "bot")
            .map((b) => (
              <FieldRow key={b.id} label={b.name}>
                <Toggle
                  label={b.name}
                  on={d.bots.includes(b.id)}
                  onChange={() => set({ bots: toggleBot(d.bots, b.id) })}
                />
              </FieldRow>
            ))}
          <p className="sub">
            {t("security.dialog.botsNote", {
              ph: `{{secret:${t("security.dialog.phName")}}}`,
            })}
          </p>
        </fieldset>
      )}
      {insecure && (
        <p className="secret-warn" role="note">
          <TriangleAlert size={16} />
          {t("security.dialog.insecure")}
        </p>
      )}
      {problem && d.name !== "" && <p className="error">{problem}</p>}
    </Dialog>
  );
}

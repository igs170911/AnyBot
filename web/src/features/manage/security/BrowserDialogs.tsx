import { useState } from "react";
import { useT } from "../../../i18n";
import type { Bot } from "../../../lib/api";
import { type BrowserProfile, browserApi } from "../../../lib/browserApi";
import { isEnter } from "../../../lib/ime";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";

/** 「新增設定檔」: one name. */
export function NewProfileDialog({
  onClose,
  onDone,
}: {
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const [name, setName] = useState("");
  const go = async () => {
    const made = await saving(() => browserApi.create(name.trim()));
    if (made) onDone();
  };
  return (
    <Dialog
      title={t("security.browser.newTitle")}
      onClose={onClose}
      confirm={{
        label: t("security.browser.create"),
        disabled: name.trim() === "",
        onClick: go,
      }}
    >
      <TextField
        autoFocus
        aria-label={t("security.browser.nameLabel")}
        placeholder={t("security.browser.nameLabel")}
        value={name}
        maxLength={60}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => isEnter(e) && name.trim() && go()}
      />
    </Dialog>
  );
}

/** 「指定給 Bot」: a switch for each Bot; a Bot can only use the profiles given to it. */
export function AssignDialog({
  profile,
  bots,
  onClose,
  onDone,
}: {
  profile: BrowserProfile;
  bots: Bot[];
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const [chosen, setChosen] = useState<number[]>(profile.bots);
  const flip = (id: number, on: boolean) =>
    setChosen(on ? [...chosen, id] : chosen.filter((b) => b !== id));
  return (
    <Dialog
      title={t("security.browser.assignTitle", { name: profile.name })}
      onClose={onClose}
      confirm={{
        label: t("security.browser.save"),
        onClick: async () => {
          const r = await saving(() => browserApi.assign(profile.id, chosen));
          if (r) onDone();
        },
      }}
    >
      {bots.length === 0 ? <p>{t("security.browser.noBots")}</p> : null}
      {bots.map((b) => (
        <FieldRow key={b.id} label={b.name}>
          <Toggle
            label={b.name}
            on={chosen.includes(b.id)}
            onChange={(on) => flip(b.id, on)}
          />
        </FieldRow>
      ))}
    </Dialog>
  );
}

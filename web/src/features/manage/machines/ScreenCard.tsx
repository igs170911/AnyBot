import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";

const MASK = "screen.mask_sensitive";

/** 螢幕操作: whether card numbers and codes are covered before the model sees the screen (FR-scr-4). */
export function ScreenCard() {
  useT();
  const [on, setOn] = useState(true);
  const load = useCallback(() => {
    api
      .getSetting(MASK)
      .then((r) => setOn(r.value !== false))
      .catch(() => undefined);
  }, []);
  useEffect(load, [load]);
  useSettingSync((c) => c.key === MASK, load);
  return (
    <Section title={t("machines.screenCard")}>
      <FieldRow label={t("machines.screenMask")}>
        <Toggle
          label={t("machines.screenMask")}
          on={on}
          onChange={(v) =>
            void saving(
              () => api.putSetting(MASK, v),
              t("machines.screenMask"),
            ).then((r) => r && setOn(r.value !== false))
          }
        />
      </FieldRow>
    </Section>
  );
}

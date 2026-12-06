import { useState } from "react";
import { useT } from "../i18n";
import { useNotify } from "../lib/useNotify";
import { BrandLogo } from "./BrandLogo";
import { Button } from "./Button";
import { CopyButton } from "./markdown/CopyButton";
import { NotifyDialog } from "./NotifyDialog";
import { PickList } from "./PickList";
import { RecoveryWords } from "./RecoveryWords";
import { Swatches } from "./Swatches";
import { Toggle } from "./Toggle";

const DOTS = ["clay", "indigo", "moss", "teal"] as const;

/** The `#/design` samples of the small controls: switch, brand mark, copy button, colour dots, the 通知 dialog. */
export function DesignExtra() {
  const t = useT();
  const [on, setOn] = useState(true);
  const [dot, setDot] = useState<(typeof DOTS)[number]>("clay");
  const [pick, setPick] = useState<string | null>("b");
  const notify = useNotify();
  const [notifying, setNotifying] = useState(false);
  return (
    <section className="ds-card">
      <h2>{t("ui.design.smallControls")}</h2>
      <div className="ds-row">
        <Toggle label={t("ui.design.toggleLabel")} on={on} onChange={setOn} />
        <BrandLogo size={32} kind="claude" />
        <BrandLogo size={32} kind="codex" />
        <CopyButton getText={() => "anybot"} />
        <Swatches
          label={t("ui.design.swatches")}
          value={dot}
          options={DOTS.map((d) => ({
            value: d,
            label: d,
            color: `var(--accent-${d})`,
          }))}
          onChange={setDot}
        />
      </div>
      <h2>{t("ui.design.pickList")}</h2>
      <PickList
        label={t("ui.design.pickList")}
        items={[
          { key: "a", text: t("ui.design.optionA"), side: "82 MB" },
          { key: "b", text: t("ui.design.optionB"), side: "81 MB" },
        ]}
        picked={pick}
        onPick={setPick}
        extra={t("ui.design.optionC")}
      />
      <div className="ds-row">
        <Button onClick={() => setNotifying(true)}>{t("notify.title")}</Button>
      </div>
      {notifying ? (
        <NotifyDialog notify={notify} close={() => setNotifying(false)} />
      ) : null}
      <RecoveryWords
        words={Array.from({ length: 24 }, (_, i) => `word${i + 1}`)}
      />
    </section>
  );
}

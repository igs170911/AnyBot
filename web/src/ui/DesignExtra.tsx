import { useState } from "react";
import { useT } from "../i18n";
import { BrandLogo } from "./BrandLogo";
import { CopyButton } from "./markdown/CopyButton";
import { Swatches } from "./Swatches";
import { Toggle } from "./Toggle";

const DOTS = ["clay", "indigo", "moss", "teal"] as const;

/** The `#/design` samples of the small controls: switch, brand mark, copy button, colour dots. */
export function DesignExtra() {
  const t = useT();
  const [on, setOn] = useState(true);
  const [dot, setDot] = useState<(typeof DOTS)[number]>("clay");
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
    </section>
  );
}

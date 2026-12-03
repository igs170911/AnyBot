import { useState } from "react";
import { useT } from "../i18n";
import { BrandLogo } from "./BrandLogo";
import { CopyButton } from "./markdown/CopyButton";
import { Toggle } from "./Toggle";

/** The `#/design` samples of the small controls: switch, brand mark, copy button. */
export function DesignExtra() {
  const t = useT();
  const [on, setOn] = useState(true);
  return (
    <section className="ds-card">
      <h2>{t("ui.design.smallControls")}</h2>
      <div className="ds-row">
        <Toggle label={t("ui.design.toggleLabel")} on={on} onChange={setOn} />
        <BrandLogo size={32} kind="claude" />
        <BrandLogo size={32} kind="codex" />
        <CopyButton getText={() => "anybot"} />
      </div>
    </section>
  );
}

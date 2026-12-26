import { ListPlus } from "lucide-react";
import { useState } from "react";
import { useT } from "../i18n";
import { useNotify } from "../lib/useNotify";
import { BrandLogo } from "./BrandLogo";
import { Button } from "./Button";
import { Checkbox } from "./Checkbox";
import { CopyButton } from "./markdown/CopyButton";
import { NotifyDialog } from "./NotifyDialog";
import { PickList } from "./PickList";
import { PromptBox } from "./PromptBox";
import { RecoveryWords } from "./RecoveryWords";
import { Splitter } from "./Splitter";
import { Swatches } from "./Swatches";
import { Toggle } from "./Toggle";

const DOTS = ["clay", "indigo", "moss", "teal"] as const;
const SAMPLE = { min: 64, max: 360, def: 200 };

/** A side pane and its splitter, the way the Bot list and the drawers resize (not kept). */
function SplitterSample() {
  const t = useT();
  const [w, setW] = useState(SAMPLE.def);
  return (
    <>
      <h2>{t("ui.design.splitter")}</h2>
      <p className="sub">{t("ui.design.splitterHint")}</p>
      <div className="ui-splitter-demo">
        <div className="ui-splitter-pane" style={{ width: w }}>
          <Splitter
            value={w}
            min={SAMPLE.min}
            max={SAMPLE.max}
            edge="end"
            label={t("ui.design.splitter")}
            onChange={setW}
            onReset={() => setW(SAMPLE.def)}
          />
        </div>
      </div>
    </>
  );
}

/** The `#/design` samples of the small controls: switch, brand mark, copy button, colour dots, the 通知 dialog. */
export function DesignExtra() {
  const t = useT();
  const [on, setOn] = useState(true);
  const [dot, setDot] = useState<(typeof DOTS)[number]>("clay");
  const [pick, setPick] = useState<string | null>("b");
  const [said, setSaid] = useState("");
  const notify = useNotify();
  const [notifying, setNotifying] = useState(false);
  return (
    <section className="ds-card">
      <h2>{t("ui.design.smallControls")}</h2>
      <div className="ds-row">
        <Toggle label={t("ui.design.toggleLabel")} on={on} onChange={setOn} />
        <Checkbox
          label={t("ui.design.checkboxLabel")}
          checked={on}
          onChange={setOn}
        />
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
      <PromptBox
        label={t("ui.design.prompt")}
        send={t("chat.loop.send")}
        value={said}
        onChange={setSaid}
        onSend={() => setSaid("")}
        later={{
          icon: ListPlus,
          label: t("now.later"),
          onClick: () => setSaid(""),
        }}
      >
        <Button size="sm">{t("ui.design.optionA")}</Button>
      </PromptBox>
      <SplitterSample />
      <RecoveryWords
        words={Array.from({ length: 24 }, (_, i) => `word${i + 1}`)}
      />
    </section>
  );
}

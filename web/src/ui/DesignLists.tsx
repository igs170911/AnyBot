import { Bot } from "lucide-react";
import { useState } from "react";
import { useT } from "../i18n";
import { MOD } from "../lib/modKey";
import { Button } from "./Button";
import { DecideChoices, DecideRow } from "./DecideRow";
import { ListRow } from "./ListRow";
import { SearchField } from "./SearchField";
import { Section } from "./Section";
import { Select } from "./Select";
import { Working } from "./Working";

/** `#/design`: lists whose title stands above the card, and what waits for the person in one. */
export function DesignLists() {
  const t = useT();
  const [pick, setPick] = useState("a");
  const [q, setQ] = useState("");
  const face = <Bot size={20} aria-hidden="true" />;
  const choices = [
    { key: "a", text: t("ui.design.optionA") },
    { key: "b", text: t("ui.design.optionB") },
  ];
  return (
    <section className="ds-card ds-wide">
      <h2>{t("ui.design.lists")}</h2>
      <Section look="attention" title={t("now.waiting")}>
        <ul>
          <li>
            <DecideRow
              lead={face}
              title={t("ui.design.askTitle")}
              meta={[t("ui.design.rowMeta1"), t("ui.design.rowTime")]}
              href="#/design"
            >
              <DecideChoices items={choices} onPick={() => undefined}>
                <a className="ui-decide-open" href="#/design">
                  {t("now.open")}
                </a>
              </DecideChoices>
            </DecideRow>
          </li>
          <li>
            <DecideRow
              lead={face}
              title={t("ui.design.askTitle")}
              meta={[t("ui.design.rowMeta2")]}
              href="#/design"
              answers={
                <>
                  <Button variant="primary">{t("now.goOn")}</Button>
                  <Button>{t("now.stop")}</Button>
                </>
              }
            />
          </li>
        </ul>
      </Section>
      <Section look="list" title={t("now.running")}>
        <ListRow
          lead={face}
          title={t("ui.design.rowTitle")}
          meta={[t("ui.design.rowMeta1")]}
          status={<Working label={t("now.running")} />}
        />
        <ListRow
          lead={face}
          title={t("ui.design.rowTitle")}
          problem={t("now.undone", { why: t("ui.toast.unreachable") })}
          actions={<Button>{t("now.retry")}</Button>}
        />
      </Section>
      <div className="ds-row">
        <Select
          soft
          label={t("ui.design.softLabel")}
          value={pick}
          options={choices.map((c) => ({
            value: c.key,
            label: c.text,
            lead: face,
          }))}
          onChange={setPick}
        />
        <SearchField
          label={t("ui.design.keysLabel")}
          keys={`${MOD} K`}
          value={q}
          onChange={setQ}
        />
      </div>
    </section>
  );
}

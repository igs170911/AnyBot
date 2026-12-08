import { Globe, SlidersHorizontal, Terminal } from "lucide-react";
import type { ComponentType } from "react";
import { type Key, t, useT } from "../i18n";
import type { BotSettings } from "../lib/api";
import { Segmented } from "./Segmented";
import { SkillsLine } from "./SkillsLine";
import { Toggle } from "./Toggle";

const TOOLS: {
  key: string;
  label: Key;
  Icon: ComponentType<{ size?: number }>;
  hint?: Key;
}[] = [
  { key: "bot.tools.files", label: "ui.ability.files", Icon: Terminal },
  { key: "bot.tools.browser", label: "ui.ability.browser", Icon: Globe },
  {
    key: "bot.tools.manage",
    label: "ui.ability.manage",
    Icon: SlidersHorizontal,
    hint: "ui.ability.manageHint",
  },
];

const MODES = (): { value: string; label: string }[] => [
  { value: "ask_all", label: t("ui.ability.askAll") },
  { value: "rules", label: t("ui.ability.rules") },
  { value: "allow_all", label: t("ui.ability.allowAll") },
];

/** The tool toggles; also used by the chat's Bot settings panel. The screen
 * setting stays in the list as a socket, not drawn until its tools exist (wiki 103). */
export function ToolToggles({
  settings,
  set,
}: {
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  const t = useT();
  return (
    <>
      {TOOLS.map(({ key, label: labelKey, Icon, hint }) => {
        const label = t(labelKey);
        return (
          <div key={key} className="line">
            <div>
              <span className="with-icon">
                <Icon size={16} />
                {label}
              </span>
              {hint ? <small className="hint">{t(hint)}</small> : null}
            </div>
            <Toggle
              label={label}
              on={settings[key]?.value === true}
              onChange={(v) =>
                set(
                  key,
                  v,
                  t(v ? "ui.ability.toggledOn" : "ui.ability.toggledOff", {
                    label,
                  }),
                )
              }
            />
          </div>
        );
      })}
    </>
  );
}

/** 能做什麼 and 權限: the tool toggles and a three-way choice. */
export function AbilityCards({
  settings,
  set,
  botId,
}: {
  /** The Bot; left out for the defaults of new Bots, which have no skills of their own. */
  botId?: number;
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  const t = useT();
  const mode = String(settings["bot.permission_mode"]?.value ?? "rules");
  return (
    <>
      <section className="card">
        <h3>{t("ui.ability.title")}</h3>
        <ToolToggles settings={settings} set={set} />
        {botId ? (
          <SkillsLine botId={botId} settings={settings} set={set} />
        ) : null}
      </section>
      <section className="card">
        <h3>{t("ui.ability.permission")}</h3>
        <Segmented
          label={t("ui.ability.permission")}
          value={mode}
          options={MODES()}
          onChange={(v) => set("bot.permission_mode", v)}
        />
      </section>
    </>
  );
}

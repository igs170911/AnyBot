import { useEffect, useRef, useState } from "react";
import { t, useT } from "../i18n";
import { api, type BotSettings, type SkillInfo } from "../lib/api";
import { skillTitle } from "../lib/skillTitle";
import { Segmented } from "./Segmented";
import { Toggle } from "./Toggle";
import { savingShown } from "./toastStore";
import "./line.css";

/**
 * 會的技能 in the 「what it can do」 card: all of them (the default) or only
 * the ticked ones (FR-skill-9). Switching a skill off in the library is not
 * done here (FR-skill-10), and the ticks stay when it is switched off (FR-skill-22).
 */
export function SkillsLine({
  botId,
  settings,
  set,
}: {
  botId: number;
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  useT();
  const mode =
    settings["bot.skills.mode"]?.value === "selected" ? "selected" : "all";
  const [library, setLibrary] = useState<SkillInfo[]>([]);
  const [ticks, setTicks] = useState<number[]>([]);
  const ids = useRef<number[]>([]);
  useEffect(() => {
    let live = true;
    Promise.all([api.skills(), api.botSkillTicks(botId)])
      .then(([all, ticked]) => {
        if (!live) return;
        setLibrary(all);
        ids.current = ticked;
        setTicks(ticked);
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [botId]);
  const options = [
    { value: "all" as const, label: t("skills.mine.all") },
    { value: "selected" as const, label: t("skills.mine.ticked") },
  ];
  const tick = (s: SkillInfo, on: boolean) => {
    const show = (shown: boolean) => {
      const others = ids.current.filter((i) => i !== s.id);
      ids.current = shown ? [...others, s.id] : others;
      setTicks(ids.current);
    };
    void savingShown(
      () => api.setBotSkillTicks(botId, ids.current),
      { show: () => show(on), back: () => show(!on) },
      t(on ? "skills.mine.on" : "skills.mine.off", { name: s.name }),
    );
  };
  return (
    <>
      <div className="line">
        <span>{t("skills.mine.title")}</span>
        <Segmented
          label={t("skills.mine.title")}
          value={mode}
          options={options}
          onChange={(v) =>
            set(
              "bot.skills.mode",
              v,
              t("skills.mine.mode", {
                label: t("skills.mine.title"),
                value: options.find((o) => o.value === v)?.label ?? v,
              }),
            )
          }
        />
      </div>
      {mode === "selected"
        ? library.map((s) => (
            <div key={s.id} className="line">
              <span title={s.description}>{skillTitle(s)}</span>
              <Toggle
                label={skillTitle(s)}
                on={ticks.includes(s.id)}
                onChange={(on) => tick(s, on)}
              />
            </div>
          ))
        : null}
    </>
  );
}

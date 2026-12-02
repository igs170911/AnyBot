import { Globe, Monitor, Terminal } from "lucide-react";
import type { ComponentType } from "react";
import type { BotSettings } from "../lib/api";
import { Segmented } from "./Segmented";
import { Toggle } from "./Toggle";

const TOOLS: {
  key: string;
  label: string;
  Icon: ComponentType<{ size?: number }>;
}[] = [
  { key: "bot.tools.files", label: "檔案與指令", Icon: Terminal },
  { key: "bot.tools.browser", label: "瀏覽器", Icon: Globe },
  { key: "bot.tools.screen", label: "螢幕", Icon: Monitor },
];

const MODES = [
  { value: "ask_all", label: "全部問我" },
  { value: "rules", label: "照規則" },
  { value: "allow_all", label: "全部放行" },
];

/** The three tool toggles; also used by the chat's Bot settings panel. */
export function ToolToggles({
  settings,
  set,
}: {
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  return (
    <>
      {TOOLS.map(({ key, label, Icon }) => (
        <div key={key} className="line">
          <span className="with-icon">
            <Icon size={16} />
            {label}
          </span>
          <Toggle
            label={label}
            on={settings[key]?.value === true}
            onChange={(v) => set(key, v, `${label}${v ? "開啟" : "關閉"}`)}
          />
        </div>
      ))}
    </>
  );
}

/** 能做什麼 and 權限: three toggles and a three-way choice. */
export function AbilityCards({
  settings,
  set,
}: {
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  const mode = String(settings["bot.permission_mode"]?.value ?? "rules");
  return (
    <>
      <section className="card">
        <h3>能做什麼</h3>
        <ToolToggles settings={settings} set={set} />
      </section>
      <section className="card">
        <h3>權限</h3>
        <Segmented
          label="權限"
          value={mode}
          options={MODES}
          onChange={(v) => set("bot.permission_mode", v)}
        />
      </section>
    </>
  );
}

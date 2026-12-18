import { Globe, Monitor, SlidersHorizontal, Terminal } from "lucide-react";
import type { ComponentType } from "react";
import { useCallback, useEffect, useState } from "react";
import { type Key, t, useT } from "../i18n";
import type { BotSettings } from "../lib/api";
import { onServerEvent } from "../lib/eventStream";
import {
  type CapabilityId,
  type CapabilityLevel,
  type CapabilityMismatch,
  type CapabilityState,
  gateApi,
} from "../lib/gateApi";
import { Button } from "./Button";
import { Segmented } from "./Segmented";
import { SkillsLine } from "./SkillsLine";
import { Toggle } from "./Toggle";
import { saving } from "./toastStore";
import "./line.css";

const TOOLS: {
  key: string;
  label: Key;
  Icon: ComponentType<{ size?: number }>;
}[] = [
  { key: "bot.tools.files", label: "ui.ability.files", Icon: Terminal },
  { key: "bot.tools.browser", label: "ui.ability.browser", Icon: Globe },
  {
    key: "bot.tools.manage",
    label: "ui.ability.manage",
    Icon: SlidersHorizontal,
  },
];

const MODES = (): { value: string; label: string }[] => [
  { value: "ask_all", label: t("ui.ability.askAll") },
  { value: "rules", label: t("ui.ability.rules") },
  { value: "allow_all", label: t("ui.ability.allowAll") },
];

function capLabel(id: CapabilityId): string {
  switch (id) {
    case "files":
      return t("ui.ability.files");
    case "browser":
      return t("ui.ability.browser");
    case "screen":
      return t("ui.ability.screen");
    case "manage":
      return t("ui.ability.manage");
    default: {
      const _never: never = id;
      return _never;
    }
  }
}

function capIcon(id: CapabilityId): ComponentType<{ size?: number }> {
  switch (id) {
    case "files":
      return Terminal;
    case "browser":
      return Globe;
    case "screen":
      return Monitor;
    case "manage":
      return SlidersHorizontal;
    default: {
      const _never: never = id;
      return _never;
    }
  }
}

function levelLabel(level: CapabilityLevel): string {
  switch (level) {
    case "off":
      return t("ui.ability.levelOff");
    case "read":
      return t("ui.ability.levelRead");
    case "workspace":
      return t("ui.ability.levelWorkspace");
    case "develop":
      return t("ui.ability.levelDevelop");
    case "interact":
      return t("ui.ability.levelInteract");
    case "look":
      return t("ui.ability.levelLook");
    case "operate":
      return t("ui.ability.levelOperate");
    case "on":
      return t("ui.ability.levelOn");
    default: {
      const _never: never = level;
      return _never;
    }
  }
}

function mismatchLabel(m: CapabilityMismatch): string {
  switch (m) {
    case "tool_on_no_rules":
      return t("ui.ability.mismatchNoRules");
    case "delete_blocked_by_wildcard_ask":
      return t("ui.ability.mismatchDeleteAsk");
    default: {
      const _never: never = m;
      return _never;
    }
  }
}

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
      {TOOLS.map(({ key, label: labelKey, Icon }) => {
        const label = t(labelKey);
        return (
          <div key={key} className="line">
            <span className="with-icon">
              <Icon size={16} />
              {label}
            </span>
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

/** Unified capability bundle levels synced atomically with tool toggles and rules. */
function CapabilityLevels({ bot }: { bot: number }) {
  useT();
  const [caps, setCaps] = useState<CapabilityState[]>([]);

  const load = useCallback(() => {
    gateApi
      .capabilities(bot)
      .then((r) => setCaps(r.capabilities))
      .catch(() => {});
  }, [bot]);

  useEffect(load, [load]);
  useEffect(
    () =>
      onServerEvent((e) => {
        if (
          (e.kind === "gate.rules_changed" || e.kind === "setting.changed") &&
          (e.bot_id ?? 0) === bot
        ) {
          load();
        }
      }),
    [bot, load],
  );

  const tiered = caps.filter((c) => c.id !== "manage");
  if (tiered.length === 0) return null;

  async function apply(id: CapabilityId, level: CapabilityLevel) {
    const label = capLabel(id);
    const res = await saving(
      () => gateApi.setCapability(bot, id, level),
      t("ui.ability.levelSaved", { label, level: levelLabel(level) }),
    );
    if (res) setCaps(res.capabilities);
  }

  return (
    <>
      <p className="sub">{t("ui.ability.bundlesHint")}</p>
      {tiered.map((cap) => {
        const Icon = capIcon(cap.id);
        const label = capLabel(cap.id);
        return (
          <div key={cap.id}>
            <div className="line">
              <span className="with-icon">
                <Icon size={16} />
                {label}
              </span>
              <Segmented
                label={`${label} ${t("ui.ability.permission")}`}
                value={cap.level}
                options={cap.levels.map((lv) => ({
                  value: lv,
                  label: levelLabel(lv),
                }))}
                onChange={(v) => void apply(cap.id, v as CapabilityLevel)}
              />
            </div>
            {cap.mismatch ? (
              <div className="line">
                <span className="sub">{mismatchLabel(cap.mismatch)}</span>
                <Button size="sm" onClick={() => void apply(cap.id, cap.level)}>
                  {t("ui.ability.align")}
                </Button>
              </div>
            ) : null}
          </div>
        );
      })}
    </>
  );
}

/** 能做什麼 and 權限: the tool toggles, unified capability levels, and a three-way choice. */
export function AbilityCards({
  settings,
  set,
  botId,
  capBot,
}: {
  /** The Bot; left out for the defaults of new Bots, which have no skills of their own. */
  botId?: number;
  /** Gate owner id (`0` for shared defaults, or Bot id) for synced capability bundles. */
  capBot?: number;
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  const t = useT();
  const mode = String(settings["bot.permission_mode"]?.value ?? "rules");
  return (
    <section className="card">
      <h3>{t("ui.ability.title")}</h3>
      <ToolToggles settings={settings} set={set} />
      {botId ? (
        <SkillsLine botId={botId} settings={settings} set={set} />
      ) : null}
      <div className="line">
        <span>{t("ui.ability.permission")}</span>
        <Segmented
          label={t("ui.ability.permission")}
          value={mode}
          options={MODES()}
          onChange={(v) => set("bot.permission_mode", v)}
        />
      </div>
      {capBot !== undefined ? <CapabilityLevels bot={capBot} /> : null}
    </section>
  );
}

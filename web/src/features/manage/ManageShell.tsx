import {
  Bot,
  Cpu,
  HardDrive,
  Lock,
  type LucideIcon,
  MessageSquare,
  Puzzle,
  SlidersHorizontal,
} from "lucide-react";
import { useEffect, useRef } from "react";
import { type Key, useT } from "../../i18n";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import { BotsPage, type NewBotSlot } from "./bots/BotsPage";
import { MachinesPage } from "./machines/MachinesPage";
import { ModelsPage } from "./models/ModelsPage";
import { SecurityPage } from "./security/SecurityPage";
import { SkillsRoute } from "./skills/SkillsRoute";
import { SystemPage } from "./system/SystemPage";

export const ITEMS: {
  id: string;
  label: Key;
  Icon: LucideIcon;
}[] = [
  { id: "bot", label: "manage.bot", Icon: Bot },
  { id: "models", label: "manage.models", Icon: Cpu },
  { id: "skills", label: "manage.skills", Icon: Puzzle },
  { id: "machines", label: "manage.machines", Icon: HardDrive },
  { id: "security", label: "manage.security", Icon: Lock },
  { id: "system", label: "manage.system", Icon: SlidersHorizontal },
];

export function ManageShell({
  item,
  sub,
  newBot,
}: {
  item: string;
  sub?: string;
  newBot: NewBotSlot;
}) {
  const t = useT();
  const current = ITEMS.find((i) => i.id === item) ?? ITEMS[0];
  const update = useUpdateAvailable();
  const here = useRef<HTMLAnchorElement>(null);
  // on a phone the sections are one sliding row: keep the open one in sight
  useEffect(() => {
    if (current)
      here.current?.scrollIntoView?.({ block: "nearest", inline: "center" });
  }, [current]);
  return (
    <div className="app manage">
      <nav className="rail" aria-label={t("manage.nav")}>
        <a href="#/" className="back">
          <MessageSquare size={16} aria-hidden="true" />
          {t("manage.chat")}
        </a>
        <h2>{t("manage.nav")}</h2>
        <ul className="entries">
          {ITEMS.map(({ id, label, Icon }) => (
            <li key={id}>
              <a
                ref={current?.id === id ? here : undefined}
                href={`#/manage/${id}`}
                className={current?.id === id ? "on" : ""}
              >
                <Icon size={18} />
                {t(label)}
                {id === "system" && update ? (
                  <Dot label={t("update.dot")} />
                ) : null}
              </a>
            </li>
          ))}
        </ul>
      </nav>
      <main className="main">
        {current?.id === "bot" ? (
          <BotsPage sub={sub} newBot={newBot} />
        ) : current?.id === "system" ? (
          <SystemPage sub={sub} />
        ) : current?.id === "security" ? (
          <SecurityPage />
        ) : current?.id === "models" ? (
          <ModelsPage sub={sub} />
        ) : current?.id === "skills" ? (
          <SkillsRoute sub={sub} />
        ) : (
          <MachinesPage />
        )}
      </main>
    </div>
  );
}

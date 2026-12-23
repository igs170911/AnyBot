import { MessageSquare } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";
import { useT } from "../../i18n";
import { MANAGE_PLACES } from "../../lib/places";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import { BotsPage, type NewBotSlot } from "./bots/BotsPage";
import { MachinesPage } from "./machines/MachinesPage";
import { ModelsPage } from "./models/ModelsPage";
import { SecurityPage } from "./security/SecurityPage";
import { SkillsRoute } from "./skills/SkillsRoute";
import { SystemPage } from "./system/SystemPage";

export function ManageShell({
  item,
  sub,
  tabs,
  newBot,
}: {
  item: string;
  sub?: string;
  /** The phone's tab bar: then the way back is there. */
  tabs?: ReactNode;
  newBot: NewBotSlot;
}) {
  const t = useT();
  const current = MANAGE_PLACES.find((i) => i.id === item) ?? MANAGE_PLACES[0];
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
        {tabs ? null : (
          <a href="#/" className="back">
            <MessageSquare size={16} aria-hidden="true" />
            {t("manage.chat")}
          </a>
        )}
        <h2>{t("manage.nav")}</h2>
        <ul className="entries">
          {MANAGE_PLACES.map(({ id, label, Icon, href }) => (
            <li key={id}>
              <a
                ref={current?.id === id ? here : undefined}
                href={href}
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
          <SecurityPage sub={sub} />
        ) : current?.id === "models" ? (
          <ModelsPage sub={sub} />
        ) : current?.id === "skills" ? (
          <SkillsRoute sub={sub} />
        ) : (
          <MachinesPage />
        )}
      </main>
      {tabs}
    </div>
  );
}

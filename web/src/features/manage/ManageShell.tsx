import {
  ArrowLeft,
  Bot,
  Cpu,
  HardDrive,
  Lock,
  Puzzle,
  SlidersHorizontal,
} from "lucide-react";
import type { ComponentType } from "react";
import { type Key, useT } from "../../i18n";
import { Page } from "../../ui/Page";
import { BotsPage } from "./bots/BotsPage";
import { ModelsPage } from "./models/ModelsPage";
import { SecurityPage } from "./security/SecurityPage";
import { SkillsRoute } from "./skills/SkillsRoute";
import { SystemPage } from "./system/SystemPage";

export const ITEMS: {
  id: string;
  label: Key;
  Icon: ComponentType<{ size?: number }>;
}[] = [
  { id: "bot", label: "manage.bot", Icon: Bot },
  { id: "models", label: "manage.models", Icon: Cpu },
  { id: "skills", label: "manage.skills", Icon: Puzzle },
  { id: "machines", label: "manage.machines", Icon: HardDrive },
  { id: "security", label: "manage.security", Icon: Lock },
  { id: "system", label: "manage.system", Icon: SlidersHorizontal },
];

export function ManageShell({ item, sub }: { item: string; sub?: string }) {
  const t = useT();
  const current = ITEMS.find((i) => i.id === item) ?? ITEMS[0];
  return (
    <div className="app manage">
      <nav className="rail" aria-label={t("manage.nav")}>
        <a href="#/" className="back">
          <ArrowLeft size={16} />
          {t("manage.chat")}
        </a>
        <h2>{t("manage.nav")}</h2>
        <ul className="entries">
          {ITEMS.map(({ id, label, Icon }) => (
            <li key={id}>
              <a
                href={`#/manage/${id}`}
                className={current?.id === id ? "on" : ""}
              >
                <Icon size={18} />
                {t(label)}
              </a>
            </li>
          ))}
        </ul>
      </nav>
      <main className="main">
        {current?.id === "bot" ? (
          <BotsPage sub={sub} />
        ) : current?.id === "system" ? (
          <SystemPage />
        ) : current?.id === "security" ? (
          <SecurityPage />
        ) : current?.id === "models" ? (
          <ModelsPage sub={sub} />
        ) : current?.id === "skills" ? (
          <SkillsRoute sub={sub} />
        ) : (
          <Page title={current ? t(current.label) : undefined}>
            <div className="empty">{t("manage.empty")}</div>
          </Page>
        )}
      </main>
    </div>
  );
}

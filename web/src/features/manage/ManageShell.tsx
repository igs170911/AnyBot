import {
  ArrowLeft,
  Bot,
  Cpu,
  HardDrive,
  Lock,
  Puzzle,
  Search,
  SlidersHorizontal,
} from "lucide-react";
import { type ComponentType, useState } from "react";
import { BotsPage } from "./bots/BotsPage";
import { ModelsPage } from "./models/ModelsPage";
import { SecurityPage } from "./security/SecurityPage";
import { SystemPage } from "./system/SystemPage";

export const ITEMS: {
  id: string;
  label: string;
  Icon: ComponentType<{ size?: number }>;
}[] = [
  { id: "bot", label: "Bot", Icon: Bot },
  { id: "models", label: "模型", Icon: Cpu },
  { id: "skills", label: "技能", Icon: Puzzle },
  { id: "machines", label: "機器", Icon: HardDrive },
  { id: "security", label: "安全", Icon: Lock },
  { id: "system", label: "系統", Icon: SlidersHorizontal },
];

export function ManageShell({ item, sub }: { item: string; sub?: string }) {
  const [query, setQuery] = useState("");
  const current = ITEMS.find((i) => i.id === item) ?? ITEMS[0];
  return (
    <div className="app manage">
      <nav className="rail" aria-label="管理">
        <a href="#/" className="back">
          <ArrowLeft size={16} />
          聊天
        </a>
        <h2>管理</h2>
        <ul className="entries">
          {ITEMS.map(({ id, label, Icon }) => (
            <li key={id}>
              <a
                href={`#/manage/${id}`}
                className={current?.id === id ? "on" : ""}
              >
                <Icon size={18} />
                {label}
              </a>
            </li>
          ))}
        </ul>
        <label className="manage-search">
          <Search size={15} />
          <input
            type="search"
            placeholder="搜尋"
            aria-label="搜尋"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </nav>
      <main className="main manage-main">
        <div className={current?.id === "models" ? "col wide" : "col"}>
          {current?.id !== "bot" && <h1>{current?.label}</h1>}
          {current?.id === "bot" ? (
            <BotsPage sub={sub} />
          ) : current?.id === "system" ? (
            <SystemPage />
          ) : current?.id === "security" ? (
            <SecurityPage />
          ) : current?.id === "models" ? (
            <ModelsPage sub={sub} />
          ) : (
            <div className="empty">這裡還是空的</div>
          )}
        </div>
      </main>
    </div>
  );
}

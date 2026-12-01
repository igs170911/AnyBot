import { Menu } from "lucide-react";
import { useState } from "react";
import { ManageShell } from "../manage/ManageShell";
import { useRoute } from "../router";
import { Rail, VIEWS } from "./Rail";

export function Shell({ onLoggedOut }: { onLoggedOut: () => void }) {
  const route = useRoute();
  const [open, setOpen] = useState(false);
  if (route.page === "manage")
    return <ManageShell item={route.item} onLoggedOut={onLoggedOut} />;
  const title = VIEWS.find((v) => v.id === route.view)?.label ?? "";
  return (
    <div className="app">
      <Rail view={route.view} open={open} close={() => setOpen(false)} />
      <main className="main">
        <header className="top">
          <button
            type="button"
            className="menu-btn"
            aria-label="選單"
            onClick={() => setOpen(true)}
          >
            <Menu size={20} />
          </button>
          <span className="title">{title || "AnyBot"}</span>
        </header>
        <div className="empty">
          {title ? "這裡還是空的" : "還沒有 Bot，先到管理新增一個"}
        </div>
      </main>
    </div>
  );
}

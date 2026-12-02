import { AppWindow, Download, X } from "lucide-react";
import type { useInstall } from "../../lib/install";
import "./pwa.css";

export type Install = ReturnType<typeof useInstall>;

/** The dismissible card at the foot of the rail. */
export function InstallCard({ install }: { install: Install }) {
  if (!install.showCard) return null;
  return (
    <aside className="install-card" aria-label="安裝成 App">
      <div className="install-head">
        <AppWindow size={14} aria-hidden="true" />
        <strong>把 AnyBot 裝成 App</strong>
        <button
          type="button"
          className="install-x"
          aria-label="先不要"
          onClick={install.closeCard}
        >
          <X size={14} />
        </button>
      </div>
      <p>有自己的視窗和 Dock 圖示，關掉也收得到通知。</p>
      <button
        type="button"
        className="install-go"
        onClick={() => void install.start()}
      >
        <Download size={14} aria-hidden="true" />
        安裝
      </button>
    </aside>
  );
}

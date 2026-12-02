import { AppWindow, Share, X } from "lucide-react";
import type { ReactNode } from "react";
import { go } from "../../lib/router";
import type { Install } from "./InstallCard";

function Sheet({
  title,
  close,
  phone,
  children,
}: {
  title: string;
  close: () => void;
  phone?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={`overlay${phone ? " sheet-wrap" : ""}`}>
      <div
        className={`dialog${phone ? " sheet" : ""}`}
        role="dialog"
        aria-label={title}
      >
        <h2>
          <AppWindow size={16} aria-hidden="true" />
          {title}
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label="關閉"
            onClick={close}
          >
            <X size={16} />
          </button>
        </h2>
        {children}
      </div>
    </div>
  );
}

/** The instructions for the ways of installing that the page cannot trigger itself. */
export function InstallDialog({ install }: { install: Install }) {
  const { dialog, closeDialog } = install;
  if (!dialog) return null;
  if (dialog === "ios") {
    return (
      <Sheet title="把 AnyBot 加到主畫面" close={closeDialog} phone>
        <ol className="steps">
          <li>
            點下面的「分享」
            <Share size={14} aria-hidden="true" />
          </li>
          <li>選「加入主畫面」</li>
          <li>從主畫面的 AnyBot 打開</li>
        </ol>
        <p className="sub">加入主畫面後才收得到通知（iOS 16.4 以上）。</p>
      </Sheet>
    );
  }
  if (dialog === "safari") {
    return (
      <Sheet title="安裝成 App" close={closeDialog}>
        <ol className="steps">
          <li>在選單列點「檔案」</li>
          <li>選「加入 Dock」</li>
          <li>從 Dock 的 AnyBot 打開</li>
        </ol>
      </Sheet>
    );
  }
  if (dialog === "manual") {
    return (
      <Sheet title="安裝成 App" close={closeDialog}>
        <p>請用瀏覽器選單裡的「安裝 AnyBot」（有些瀏覽器叫「加到主畫面」）。</p>
      </Sheet>
    );
  }
  return (
    <Sheet title="要安裝成 App，請先打開 https" close={closeDialog}>
      <p className="sub">
        現在是用 http 連線，瀏覽器不讓網頁安裝成 App。先在「系統」頁打開
        https，再回來安裝。
      </p>
      <div className="actions">
        <button
          type="button"
          className="btn primary"
          onClick={() => {
            closeDialog();
            go("#/manage/system");
          }}
        >
          前往系統設定
        </button>
      </div>
    </Sheet>
  );
}

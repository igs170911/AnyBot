import type { ReactNode } from "react";
import "./page.css";

/** The frame of a full-window page (任務, 檔案): its own scroll and a centred column. */
export function Page({
  title,
  actions,
  children,
}: {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="pg">
      <div className="pg-col">
        <div className="pg-head">
          <h1>{title}</h1>
          {actions}
        </div>
        {children}
      </div>
    </div>
  );
}

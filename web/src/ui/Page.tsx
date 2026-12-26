import { ArrowLeft } from "lucide-react";
import type { ReactNode } from "react";
import "./page.css";

/** The kinds of page (docs/UI.md 第二節): a list, a list in columns side by side, a settings page, or a full-window tool. */
export type PageKind = "list" | "board" | "settings" | "full";

/**
 * The frame of every routed page: its own scroll, one column (`--col`), one
 * header (the title, then at most one action or one Segmented `tabs`), and an
 * optional 「← 上一層」 line above the title. `board` is wider, `full` has no column limit.
 */
export function Page({
  kind = "list",
  title,
  back,
  actions,
  tabs,
  children,
}: {
  kind?: PageKind;
  title?: string;
  /** Where 「← …」 goes back to. */
  back?: { label: string; href: string };
  actions?: ReactNode;
  /** A Segmented for the page's own tabs; sits where the action would. */
  tabs?: ReactNode;
  children: ReactNode;
}) {
  const head = title !== undefined || tabs || actions;
  return (
    <div className={`pg pg-${kind}`}>
      <div className="pg-col">
        {back ? (
          <a className="pg-back" href={back.href}>
            <ArrowLeft size={16} aria-hidden="true" />
            {back.label}
          </a>
        ) : null}
        {head ? (
          <div className="pg-head">
            {title !== undefined ? (
              <h1>{title}</h1>
            ) : (
              <span className="pg-fill" />
            )}
            {tabs}
            {actions}
          </div>
        ) : null}
        {children}
      </div>
    </div>
  );
}

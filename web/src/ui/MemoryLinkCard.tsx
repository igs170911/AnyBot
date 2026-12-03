import { Brain } from "lucide-react";
import type { ReactNode } from "react";
import "./parts.css";

/** The id of a note in a link a Bot wrote, when the link points at the memory page (`#/memory/12`). */
export function memoryIdOf(href: string | undefined): number | null {
  if (!href) return null;
  const m = /^(?:https?:\/\/[^/]+)?\/?#\/memory\/(\d+)\/?$/.exec(href);
  return m?.[1] ? Number(m[1]) : null;
}

/** A link a Bot wrote that points at one of its notes, as a small card that opens the note. */
export function MemoryLinkCard({
  id,
  children,
}: {
  id: number;
  children?: ReactNode;
}) {
  return (
    <a className="ui-mem-card" href={`#/memory/${id}`}>
      <Brain size={16} aria-hidden="true" />
      <b>{children}</b>
    </a>
  );
}

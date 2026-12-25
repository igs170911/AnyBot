import type { ReactNode } from "react";
import "./parts.css";

/** A tile of a grid (Bots, file thumbnails): the picture, the name centred under it, and maybe two grey lines (`note`). */
export function TileCard({
  name,
  href,
  onClick,
  selected,
  note,
  children,
}: {
  name: string;
  note?: string;
  href?: string;
  onClick?: () => void;
  /** For a tile that picks one of several: shows it picked. */
  selected?: boolean;
  children: ReactNode;
}) {
  const body = (
    <>
      <span className="ui-tile-pic">{children}</span>
      <span className="ui-tile-name">{name}</span>
      {note ? <span className="ui-tile-note">{note}</span> : null}
    </>
  );
  if (href !== undefined)
    return (
      <a className="ui-tile" href={href}>
        {body}
      </a>
    );
  return (
    <button
      type="button"
      className={`ui-tile${selected ? " on" : ""}`}
      aria-pressed={selected}
      onClick={onClick}
    >
      {body}
    </button>
  );
}

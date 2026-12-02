import { type ReactNode, useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { AttachmentInfo, Bot } from "../../lib/api";
import { FileCard } from "./Attachments";
import { type MenuItem, MessageMenu, useLongPress } from "./MessageMenu";

/** The row of a message: its ⋯ menu, which a long press also opens. */
export function Row(props: {
  className: string;
  seq: number;
  items: MenuItem[] | null;
  children: ReactNode;
  menuFirst?: boolean;
}) {
  useT();
  const [open, setOpen] = useState(false);
  const press = useLongPress(() => setOpen(true));
  const menu = props.items ? (
    <MessageMenu items={props.items} open={open} setOpen={setOpen} />
  ) : null;
  return (
    <div className={props.className} data-seq={props.seq} {...press}>
      {props.menuFirst ? menu : null}
      {props.children}
      {props.menuFirst ? null : menu}
    </div>
  );
}

/** The files that went with a message, under its words. */
export function Files({ files }: { files?: AttachmentInfo[] }) {
  if (!files || files.length === 0) return null;
  return (
    <div className="att-list">
      {files.map((f) => (
        <FileCard key={f.id} file={f} />
      ))}
    </div>
  );
}

export function Speaker({ who }: { who: Bot }) {
  return (
    <p className="speaker">
      <BotFace face={who.face} scale={2} />
      <b>{who.name}</b>
    </p>
  );
}

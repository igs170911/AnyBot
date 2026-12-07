import type { ReactNode } from "react";
import { FileLinkCard } from "../files/FileLinkCard";
import { fileIdOf } from "../files/fileLink";
import { MemoryLinkCard, memoryIdOf } from "../MemoryLinkCard";
import { MentionText } from "../Mention";

const URL_RE = /(https?:\/\/[^\s<>"'）)」』，。]+)/g;

/** The host of an absolute http(s) URL, or undefined. */
export function hostOf(href: string): string | undefined {
  try {
    const u = new URL(href);
    return u.protocol === "http:" || u.protocol === "https:"
      ? u.hostname
      : undefined;
  } catch {
    return undefined;
  }
}

/** A link that opens in a new tab, with the domain after it in small type; a page of this app opens in place. */
export function SafeLink(props: { href?: string; children?: ReactNode }) {
  const { href, children } = props;
  const safe = href && /^(https?:|mailto:|tel:|\/|#)/i.test(href);
  if (!href || !safe) return <span>{children}</span>;
  const noteId = memoryIdOf(href);
  if (noteId !== null)
    return <MemoryLinkCard id={noteId}>{children}</MemoryLinkCard>;
  const fileId = fileIdOf(href);
  if (fileId) return <FileLinkCard id={fileId}>{children}</FileLinkCard>;
  // a page of this app (`#/manage/security`): open it here, not in a new tab
  if (href.startsWith("#/")) return <a href={href}>{children}</a>;
  const host = hostOf(href);
  return (
    <>
      <a href={href} target="_blank" rel="noopener noreferrer">
        {children}
      </a>
      {host ? <small className="md-host">{host}</small> : null}
    </>
  );
}

/** Plain text in which web addresses are clickable (used for your own messages). */
export function Linkify({ text }: { text: string }) {
  let at = 0;
  return (
    <>
      {text.split(URL_RE).map((p, i) => {
        const key = at;
        at += p.length;
        return i % 2 === 1 ? (
          <a key={key} href={p} target="_blank" rel="noopener noreferrer">
            {p}
          </a>
        ) : (
          <MentionText key={key} text={p} />
        );
      })}
    </>
  );
}

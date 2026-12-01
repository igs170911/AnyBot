import type { ComponentProps, ReactNode } from "react";
import { memo } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { CodeBlock } from "./CodeBlock";
import { SafeLink } from "./Linkify";
import { Table } from "./Table";
import "./markdown.css";

type Components = NonNullable<
  ComponentProps<typeof ReactMarkdown>["components"]
>;

/** True when the text ends inside a fenced code block that was never closed. */
export function hasOpenFence(text: string): boolean {
  let marker = "";
  for (const line of text.split("\n")) {
    const m = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (!m?.[1]) continue;
    if (!marker) marker = m[1];
    else if (
      m[1][0] === marker[0] &&
      m[1].length >= marker.length &&
      line.trim() === m[1]
    )
      marker = "";
  }
  return marker !== "";
}

function textOf(node: unknown): string {
  const n = node as { type: string; value?: string; children?: unknown[] };
  if (n.type === "text") return n.value ?? "";
  return (n.children ?? []).map(textOf).join("");
}

function makeComponents(live: boolean, total: number): Components {
  return {
    a: ({ href, children }) => <SafeLink href={href}>{children}</SafeLink>,
    table: ({ children }) => <Table>{children}</Table>,
    img: ({ alt }) => <span className="md-img-off">{alt}</span>,
    pre: ({ node, children }) => {
      const code = node?.children[0];
      if (code?.type !== "element" || code.tagName !== "code")
        return <pre>{children}</pre>;
      const cls = code.properties?.className;
      const lang = (Array.isArray(cls) ? cls.map(String) : [])
        .find((c) => c.startsWith("language-"))
        ?.slice(9);
      const text = textOf(code).replace(/\n$/, "");
      const end = node?.position?.end.offset ?? 0;
      return <CodeBlock code={text} lang={lang} live={live && end >= total} />;
    },
  };
}

/** A reply's Markdown, laid out like a chat answer. Raw HTML is never run. */
export const Markdown = memo(function Markdown(props: {
  text: string;
  /** The text is still arriving. */
  streaming?: boolean;
}): ReactNode {
  const { text, streaming = false } = props;
  const live = streaming && hasOpenFence(text);
  return (
    <div className="md">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={makeComponents(live, text.trimEnd().length)}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
});

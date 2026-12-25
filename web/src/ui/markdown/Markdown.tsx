import {
  Info,
  Lightbulb,
  type LucideIcon,
  MessageSquareWarning,
  OctagonAlert,
  TriangleAlert,
} from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import {
  Children,
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkAlert from "remark-github-blockquote-alert";
import type { PluggableList } from "unified";
import { type Key, t } from "../../i18n";
import { type MentionBot, useMentionBots } from "../../lib/mentions";
import { Mention } from "../Mention";
import { CodeBlock } from "./CodeBlock";
import { Diagram } from "./diagram/Diagram";
import { diagramKind } from "./diagram/kind";
import { GalleryContext, Image, Lightbox } from "./Image";
import { SafeLink } from "./Linkify";
import { rehypePoints } from "./rehypePoints";
import { MENTION_HREF, remarkMention } from "./remarkMention";
import { remarkReading } from "./remarkReading";
import { Table, Th } from "./Table";
import { TickedSend } from "./TickedSend";
import { Widget } from "./widget/Widget";
import { WidgetDrawing } from "./widget/WidgetDrawing";
import { wrapLooseWidgets } from "./wrapLooseWidgets";
import "./markdown.css";
import "./rich.css";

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

const ALERT_TITLES: Record<string, Key> = {
  NOTE: "ui.md.alert.note",
  TIP: "ui.md.alert.tip",
  IMPORTANT: "ui.md.alert.important",
  WARNING: "ui.md.alert.warning",
  CAUTION: "ui.md.alert.caution",
};

const ALERT_ICONS: Record<string, LucideIcon> = {
  NOTE: Info,
  TIP: Lightbulb,
  IMPORTANT: MessageSquareWarning,
  WARNING: TriangleAlert,
  CAUTION: OctagonAlert,
};

/** The callout title: a Lucide icon (not the plugin's own octicon) and the kind in Chinese. */
function alertTitle(children: ReactNode): ReactNode {
  const parts = Array.isArray(children) ? children : [children];
  const kind = parts.find(
    (c): c is string => typeof c === "string" && c.trim() in ALERT_ICONS,
  );
  if (!kind) return children;
  const Icon = ALERT_ICONS[kind.trim()] ?? Info;
  return (
    <>
      <Icon size={15} aria-hidden="true" className="alert-icon" />
      {ALERT_TITLES[kind.trim()] ? t(ALERT_TITLES[kind.trim()] as Key) : kind}
    </>
  );
}

function textOf(node: unknown): string {
  const n = node as { type: string; value?: string; children?: unknown[] };
  if (n.type === "text") return n.value ?? "";
  return (n.children ?? []).map(textOf).join("");
}

/** The words of a checklist's line, without the lines nested under it. */
function lineOf(node: unknown): string {
  const kids = (node as { children?: unknown[] } | undefined)?.children ?? [];
  const own = kids.filter(
    (k) => !["ul", "ol"].includes((k as { tagName?: string }).tagName ?? ""),
  );
  return own.map(textOf).join("").trim();
}

/** Where the arriving text ends; read while rendering, so the parts below stay the same functions. */
type Arriving = { current: { live: boolean; total: number } };

/** Made once per Bot list: new functions each render would unmount every block on every token. */
function makeComponents(at: Arriving, bots: MentionBot[]): Components {
  return {
    a: ({ href, children }) => {
      if (href?.startsWith(MENTION_HREF)) {
        const bot = bots.find(
          (b) => b.id === Number(href.slice(MENTION_HREF.length)),
        );
        if (bot) return <Mention bot={bot}>{children}</Mention>;
      }
      return <SafeLink href={href}>{children}</SafeLink>;
    },
    li: ({ node, className, children }) => {
      const task =
        className === "task-list-item" ? node?.children[0] : undefined;
      if (task?.type !== "element" || task.tagName !== "input")
        return <li className={className}>{children}</li>;
      const rest = Children.toArray(children).slice(1);
      const text = lineOf(node);
      return (
        <li className={className} key={text}>
          <input
            type="checkbox"
            aria-label={text}
            defaultChecked={Boolean(task.properties.checked)}
          />
          {rest}
        </li>
      );
    },
    table: ({ children }) => <Table>{children}</Table>,
    th: ({ children }) => <Th>{children}</Th>,
    p: ({ className, children }) => (
      <p className={className}>
        {className === "markdown-alert-title" ? alertTitle(children) : children}
      </p>
    ),
    img: ({ src, alt }) => (
      <Image src={typeof src === "string" ? src : undefined} alt={alt} />
    ),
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
      const { live, total } = at.current;
      if (lang === "widget")
        return live && end >= total ? (
          <WidgetDrawing />
        ) : (
          <Widget code={text} />
        );
      const kind = diagramKind(lang, text);
      if (kind && !(live && end >= total))
        return <Diagram kind={kind} code={text} lang={lang ?? ""} />;
      return <CodeBlock code={text} lang={lang} live={live && end >= total} />;
    },
  };
}

type MathPlugins = {
  remark: PluggableList;
  rehype: PluggableList;
};

const MAYBE_MATH = /\$|\\\(|\\\[/;

/** Loads the formula libraries only once a reply seems to contain a formula. */
function useMath(text: string): MathPlugins | undefined {
  const [plugins, setPlugins] = useState<MathPlugins>();
  const wanted = MAYBE_MATH.test(text);
  useEffect(() => {
    if (!wanted || plugins) return;
    let alive = true;
    void Promise.all([
      import("remark-math"),
      import("rehype-katex"),
      import("katex/dist/katex.min.css"),
    ])
      .then(([rm, rk]) => {
        if (alive)
          setPlugins({
            remark: [rm.default],
            rehype: [[rk.default, { throwOnError: false, strict: "ignore" }]],
          });
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [wanted, plugins]);
  return plugins;
}

/** A reply's Markdown, laid out like a chat answer. Raw HTML is never run. */
export const Markdown = memo(function Markdown(props: {
  text: string;
  /** The text is still arriving. */
  streaming?: boolean;
  /** Give long chat answers paragraph breaks without editing their source. */
  reading?: boolean;
}): ReactNode {
  const { text, streaming = false } = props;
  const rendered = useMemo(() => wrapLooseWidgets(text), [text]);
  const live = streaming && hasOpenFence(rendered);
  const math = useMath(rendered);
  const bots = useMentionBots();
  const mention = useMemo(() => remarkMention(bots), [bots]);
  const at = useRef({ live, total: 0 });
  at.current = { live, total: rendered.trimEnd().length };
  const parts = useMemo(() => makeComponents(at, bots), [bots]);
  const root = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState<{ srcs: string[]; index: number }>();
  const open = useCallback((src: string) => {
    const srcs = Array.from(
      root.current?.querySelectorAll<HTMLImageElement>("img.md-img") ?? [],
    ).map((i) => i.getAttribute("src") ?? "");
    setBox({ srcs, index: Math.max(0, srcs.indexOf(src)) });
  }, []);
  return (
    <div className="md" ref={root}>
      <GalleryContext.Provider value={open}>
        <ReactMarkdown
          remarkPlugins={[
            remarkGfm,
            remarkAlert,
            mention,
            ...(math?.remark ?? []),
            ...(props.reading ? [remarkReading] : []),
          ]}
          rehypePlugins={[rehypePoints, ...(math?.rehype ?? [])]}
          components={parts}
        >
          {rendered}
        </ReactMarkdown>
      </GalleryContext.Provider>
      {streaming ? null : <TickedSend root={root} />}
      {box ? (
        <Lightbox
          srcs={box.srcs}
          index={box.index}
          onIndex={(index) => setBox({ srcs: box.srcs, index })}
          onClose={() => setBox(undefined)}
        />
      ) : null}
    </div>
  );
});

import type { Element, ElementContent, Root } from "hast";
import bash from "highlight.js/lib/languages/bash";
import c from "highlight.js/lib/languages/c";
import cpp from "highlight.js/lib/languages/cpp";
import csharp from "highlight.js/lib/languages/csharp";
import css from "highlight.js/lib/languages/css";
import diff from "highlight.js/lib/languages/diff";
import go from "highlight.js/lib/languages/go";
import java from "highlight.js/lib/languages/java";
import javascript from "highlight.js/lib/languages/javascript";
import json from "highlight.js/lib/languages/json";
import kotlin from "highlight.js/lib/languages/kotlin";
import markdown from "highlight.js/lib/languages/markdown";
import python from "highlight.js/lib/languages/python";
import ruby from "highlight.js/lib/languages/ruby";
import rust from "highlight.js/lib/languages/rust";
import sql from "highlight.js/lib/languages/sql";
import swift from "highlight.js/lib/languages/swift";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import yaml from "highlight.js/lib/languages/yaml";
import { createLowlight } from "lowlight";
import type { ReactNode } from "react";

const lowlight = createLowlight({
  bash,
  c,
  cpp,
  csharp,
  css,
  diff,
  go,
  java,
  javascript,
  json,
  kotlin,
  markdown,
  python,
  ruby,
  rust,
  sql,
  swift,
  typescript,
  xml,
  yaml,
});

// html is xml in highlight.js
lowlight.registerAlias({ xml: ["html"] });

/** True when the language is one of the registered ones (or an alias). */
export function knownLanguage(lang: string): boolean {
  return lowlight.registered(lang);
}

function toNode(node: ElementContent, key: number): ReactNode {
  if (node.type === "text") return node.value;
  if (node.type !== "element") return null;
  const cls = (node as Element).properties?.className;
  const className = Array.isArray(cls) ? cls.join(" ") : undefined;
  return (
    <span key={key} className={className}>
      {node.children.map(toNode)}
    </span>
  );
}

/** Highlighted code as React nodes; plain text for unknown languages. */
export function highlight(code: string, lang: string | undefined): ReactNode {
  if (!lang || !knownLanguage(lang)) return code;
  let tree: Root;
  try {
    tree = lowlight.highlight(lang, code);
  } catch {
    return code;
  }
  return (tree.children as ElementContent[]).map(toNode);
}

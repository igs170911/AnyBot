import type { Element, ElementContent, Root } from "hast";
import type { LanguageFn } from "highlight.js";
import { createLowlight } from "lowlight";
import type { ReactNode } from "react";

const lowlight = createLowlight();

/** The 20 languages, each loaded on first use so they stay out of the main bundle. */
const LOADERS: Record<string, () => Promise<{ default: LanguageFn }>> = {
  bash: () => import("highlight.js/lib/languages/bash"),
  c: () => import("highlight.js/lib/languages/c"),
  cpp: () => import("highlight.js/lib/languages/cpp"),
  csharp: () => import("highlight.js/lib/languages/csharp"),
  css: () => import("highlight.js/lib/languages/css"),
  diff: () => import("highlight.js/lib/languages/diff"),
  go: () => import("highlight.js/lib/languages/go"),
  java: () => import("highlight.js/lib/languages/java"),
  javascript: () => import("highlight.js/lib/languages/javascript"),
  json: () => import("highlight.js/lib/languages/json"),
  kotlin: () => import("highlight.js/lib/languages/kotlin"),
  markdown: () => import("highlight.js/lib/languages/markdown"),
  python: () => import("highlight.js/lib/languages/python"),
  ruby: () => import("highlight.js/lib/languages/ruby"),
  rust: () => import("highlight.js/lib/languages/rust"),
  sql: () => import("highlight.js/lib/languages/sql"),
  swift: () => import("highlight.js/lib/languages/swift"),
  typescript: () => import("highlight.js/lib/languages/typescript"),
  xml: () => import("highlight.js/lib/languages/xml"),
  yaml: () => import("highlight.js/lib/languages/yaml"),
};

const ALIASES: Record<string, string> = {
  sh: "bash",
  shell: "bash",
  zsh: "bash",
  "c++": "cpp",
  cc: "cpp",
  "c#": "csharp",
  cs: "csharp",
  golang: "go",
  js: "javascript",
  jsx: "javascript",
  mjs: "javascript",
  kt: "kotlin",
  md: "markdown",
  py: "python",
  rb: "ruby",
  rs: "rust",
  ts: "typescript",
  tsx: "typescript",
  html: "xml",
  yml: "yaml",
};

function canonical(lang: string): string | undefined {
  const l = lang.toLowerCase();
  const name = ALIASES[l] ?? l;
  return LOADERS[name] ? name : undefined;
}

/** True when the language is one of the supported ones (or an alias). */
export function knownLanguage(lang: string): boolean {
  return canonical(lang) !== undefined;
}

/** True when the language's grammar is already loaded. */
export function languageReady(lang: string): boolean {
  const name = canonical(lang);
  return name !== undefined && lowlight.registered(name);
}

/** Loads the grammar of a language; resolves when it can be used. */
export async function loadLanguage(lang: string): Promise<void> {
  const name = canonical(lang);
  const load = name ? LOADERS[name] : undefined;
  if (!name || !load || lowlight.registered(name)) return;
  lowlight.register({ [name]: (await load()).default });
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
  const name = lang ? canonical(lang) : undefined;
  if (!name || !lowlight.registered(name)) return code;
  let tree: Root;
  try {
    tree = lowlight.highlight(name, code);
  } catch {
    return code;
  }
  return (tree.children as ElementContent[]).map(toNode);
}

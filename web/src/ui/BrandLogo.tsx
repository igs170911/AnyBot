import { Cloud, Cpu, Terminal } from "lucide-react";
import type { Locality } from "../lib/api";
import {
  agentBrand,
  type Brand,
  providerBrand,
  serviceBrand,
} from "./brand/brand";
import { MARKS } from "./brand/marks";

/** Letter tiles for brands without an official asset. Swap an entry for a mark in marks.ts later. */
const MONOGRAMS: Record<string, { text: string; color: string; dark: string }> =
  {
    grok: { text: "Gk", color: "#111111", dark: "#3a3835" },
    xai: { text: "Gk", color: "#111111", dark: "#3a3835" },
  };

const MARK_OF: Partial<Record<Brand, string>> = { codex: "openai" };

type Props = {
  size?: number;
  /** An external agent kind (claude, codex, gemini, cursor, opencode, grok). */
  kind?: string | null;
  /** An API service address (used when `kind` is not given). */
  baseUrl?: string;
  locality?: Locality;
  /** A saved service of either kind. */
  provider?: Parameters<typeof providerBrand>[0];
};

/** A small rounded tile with the vendor mark of an agent or service. */
export function BrandLogo({
  size = 32,
  kind,
  baseUrl,
  locality,
  provider,
}: Props) {
  const brand: Brand = provider
    ? providerBrand(provider)
    : kind !== undefined
      ? agentBrand(kind)
      : serviceBrand(baseUrl ?? "", locality);
  const box = {
    width: size,
    height: size,
    borderRadius: Math.round(size * 0.28),
  };
  const inner = Math.round(size * 0.58);
  const mark = MARKS[MARK_OF[brand] ?? brand];
  if (mark) {
    const ink = mark.fill === "ink";
    return (
      <span
        className={ink ? "logo ink" : "logo"}
        style={{
          ...box,
          ...(ink
            ? {}
            : {
                background: `color-mix(in srgb, ${mark.fill} 14%, var(--card))`,
              }),
        }}
        aria-hidden="true"
      >
        <svg
          width={inner}
          height={inner}
          viewBox={mark.viewBox}
          fill={ink ? "var(--ink)" : mark.fill}
          role="img"
          aria-label={brand}
        >
          <path d={mark.d} />
        </svg>
      </span>
    );
  }
  const mono = MONOGRAMS[brand];
  if (mono) {
    return (
      <span
        className="logo mono"
        style={{
          ...box,
          fontSize: Math.round(size * 0.4),
          // brand tile colours; the dark one is picked by CSS
          ["--b" as string]: mono.color,
          ["--bd" as string]: mono.dark,
        }}
        aria-hidden="true"
      >
        {mono.text}
      </span>
    );
  }
  const Icon = brand === "terminal" ? Terminal : brand === "cpu" ? Cpu : Cloud;
  return (
    <span className="logo generic" style={box} aria-hidden="true">
      <Icon size={Math.round(size * 0.52)} />
    </span>
  );
}

import { Pipette } from "lucide-react";
import { useEffect, useState } from "react";
import {
  PALETTES,
  parseHex,
  recentColors,
  rememberColor,
  toHsv,
  withHue,
} from "../../../../avatar/colors";
import { paletteLabel } from "../../../../avatar/names";
import { t, useT } from "../../../../i18n";
import { RowButton } from "../../../../ui/RowButton";
import { Slider } from "../../../../ui/Slider";
import { TextField } from "../../../../ui/TextField";

type EyeDropperCtor = new () => { open: () => Promise<{ sRGBHex: string }> };

const RAINBOW =
  "linear-gradient(90deg, hsl(0 100% 50%), hsl(60 100% 50%), hsl(120 100% 50%), hsl(180 100% 50%), hsl(240 100% 50%), hsl(300 100% 50%), hsl(360 100% 50%))";

/** Pick a colour: palettes, hue, opacity, hex, recently used. */
export function ColorCard({
  title,
  color,
  alpha,
  pick,
  setAlpha,
  tabs,
}: {
  title: string;
  color: string;
  /** Opacity in percent; leave out for layers that cannot be see-through. */
  alpha?: number;
  pick: (hex: string) => void;
  setAlpha?: (a: number) => void;
  /** A switch between the layer's colours (item: main, second). */
  tabs?: React.ReactNode;
}) {
  useT();
  const [palette, setPalette] = useState(PALETTES[0]?.id);
  const [text, setText] = useState(color);
  const [recent, setRecent] = useState(recentColors);
  useEffect(() => setText(color), [color]);
  const colors = PALETTES.find((p) => p.id === palette)?.colors ?? [];
  const set = (hex: string, remember = true) => {
    pick(hex);
    if (remember) setRecent(rememberColor(hex));
  };
  const Dropper = (window as unknown as { EyeDropper?: EyeDropperCtor })
    .EyeDropper;
  const a = alpha ?? 100;
  const [hue] = toHsv(color);
  return (
    <section className="fe-color" aria-label={t("face.color.of", { title })}>
      <div className="fe-color-head">
        <span className="fe-checker big" aria-hidden>
          <i style={{ background: color, opacity: a / 100 }} />
        </span>
        <div className="fe-color-title">
          <b>{t("face.color.of", { title })}</b>
          <small className="mono">
            {color.toUpperCase()} ·{" "}
            {a === 100
              ? t("face.color.opaque")
              : t("face.color.opacity", { n: a })}
          </small>
        </div>
        {tabs}
        <div
          className="fe-pal"
          role="tablist"
          aria-label={t("face.color.palette")}
        >
          {PALETTES.map((p) => (
            <RowButton
              key={p.id}
              role="tab"
              aria-selected={p.id === palette}
              className={p.id === palette ? "on" : ""}
              onClick={() => setPalette(p.id)}
            >
              {paletteLabel(p.id)}
            </RowButton>
          ))}
        </div>
      </div>
      <div className="fe-swatches">
        {colors.map((c) => (
          <RowButton
            key={c}
            className={`fe-sw${c === color ? " on" : ""}`}
            style={{ background: c }}
            aria-label={t("face.color.pick", { c })}
            onClick={() => set(c)}
          />
        ))}
        {Dropper && (
          <RowButton
            className="fe-sw tool"
            aria-label={t("face.color.dropper")}
            onClick={() =>
              void new Dropper()
                .open()
                .then((r) => set(r.sRGBHex))
                .catch(() => undefined)
            }
          >
            <Pipette size={14} />
          </RowButton>
        )}
        <TextField
          className="mono fe-hex"
          aria-label={t("face.color.custom")}
          value={text}
          maxLength={7}
          onChange={(e) => {
            setText(e.target.value);
            const hex = parseHex(e.target.value);
            if (hex && e.target.value.length === 7) set(hex, false);
          }}
          onBlur={() => setRecent(rememberColor(color))}
        />
        {recent.length > 0 && (
          <span className="fe-recent">
            <small>{t("face.color.recent")}</small>
            {recent.slice(0, 6).map((c) => (
              <RowButton
                key={c}
                className="fe-sw sm"
                style={{ background: c }}
                aria-label={t("face.color.recentC", { c })}
                onClick={() => set(c, false)}
              />
            ))}
          </span>
        )}
      </div>
      <div className="fe-slider">
        <span>{t("face.color.hue")}</span>
        <Slider
          min={0}
          max={359}
          value={hue}
          style={{ background: RAINBOW }}
          aria-label={t("face.color.hue")}
          onChange={(e) => set(withHue(color, Number(e.target.value)), false)}
          onPointerUp={() => setRecent(rememberColor(color))}
        />
        <em>{hue}°</em>
      </div>
      {setAlpha && (
        <div className="fe-slider">
          <span>{t("face.color.alpha")}</span>
          <Slider
            className="alpha"
            min={5}
            max={100}
            value={a}
            style={
              {
                "--fe-tint": color,
              } as React.CSSProperties
            }
            aria-label={t("face.color.alpha")}
            onChange={(e) => setAlpha(Number(e.target.value))}
          />
          <em>{a}%</em>
        </div>
      )}
    </section>
  );
}

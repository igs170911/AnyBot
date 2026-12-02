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
    <section className="fe-color" aria-label={`${title}的顏色`}>
      <div className="fe-color-head">
        <span className="fe-checker big" aria-hidden>
          <i style={{ background: color, opacity: a / 100 }} />
        </span>
        <div className="fe-color-title">
          <b>{title}的顏色</b>
          <small className="mono">
            {color.toUpperCase()} · {a === 100 ? "不透明" : `透明度 ${a}%`}
          </small>
        </div>
        {tabs}
        <div className="fe-pal" role="tablist" aria-label="色盤">
          {PALETTES.map((p) => (
            <button
              key={p.id}
              type="button"
              role="tab"
              aria-selected={p.id === palette}
              className={p.id === palette ? "on" : ""}
              onClick={() => setPalette(p.id)}
            >
              {p.label}
            </button>
          ))}
        </div>
      </div>
      <div className="fe-swatches">
        {colors.map((c) => (
          <button
            key={c}
            type="button"
            className={`fe-sw${c === color ? " on" : ""}`}
            style={{ background: c }}
            aria-label={`顏色 ${c}`}
            onClick={() => set(c)}
          />
        ))}
        {Dropper && (
          <button
            type="button"
            className="fe-sw tool"
            aria-label="吸管"
            onClick={() =>
              void new Dropper()
                .open()
                .then((r) => set(r.sRGBHex))
                .catch(() => undefined)
            }
          >
            <Pipette size={14} />
          </button>
        )}
        <input
          className="mono fe-hex"
          aria-label="自訂顏色"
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
            <small>最近用過</small>
            {recent.slice(0, 6).map((c) => (
              <button
                key={c}
                type="button"
                className="fe-sw sm"
                style={{ background: c }}
                aria-label={`最近 ${c}`}
                onClick={() => set(c, false)}
              />
            ))}
          </span>
        )}
      </div>
      <label className="fe-slider">
        <span>色相</span>
        <input
          type="range"
          min={0}
          max={359}
          value={hue}
          style={{ background: RAINBOW }}
          aria-label="色相"
          onChange={(e) => set(withHue(color, Number(e.target.value)), false)}
          onPointerUp={() => setRecent(rememberColor(color))}
        />
        <em>{hue}°</em>
      </label>
      {setAlpha && (
        <label className="fe-slider">
          <span>透明度</span>
          <input
            type="range"
            className="alpha"
            min={5}
            max={100}
            value={a}
            style={
              {
                "--fe-tint": color,
              } as React.CSSProperties
            }
            aria-label="透明度"
            onChange={(e) => setAlpha(Number(e.target.value))}
          />
          <em>{a}%</em>
        </label>
      )}
    </section>
  );
}

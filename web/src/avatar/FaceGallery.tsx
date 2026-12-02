import { BotFace } from "./BotFace";
import { EYE_LABEL, MOUTH_LABEL } from "./expressions";
import { EYES, type FaceData, MOUTHS, PATTERNS, wornCount } from "./face";
import { ITEMS, SLOT_LABEL } from "./items";
import { LOOKS } from "./looks";
import { PATTERN_LABEL } from "./patterns";
import "./gallery.css";

const base: FaceData = {
  shape: "squircle",
  accessory: null,
  color: "#ffc8dd",
  eyes: "dot",
  mouth: "smile",
};

const STATE_ROWS = [
  ["閒著", "idle", { eyes: "cool", mouth: "grin" }],
  ["想事情", "think", { eyes: "spiral", mouth: "flat" }],
  ["寫回答", "type", { eyes: "sleepy", mouth: "o" }],
  ["等你", "wait", { eyes: "wide", mouth: "o" }],
  ["做完", "done", { eyes: "star", mouth: "open" }],
  ["失敗", "fail", { eyes: "x", mouth: "flat" }],
] as const;

/** `#/faces`: every look, expression, pattern and item on one page, for checking the art. */
export function FaceGallery() {
  const hero = LOOKS[0]?.face ?? base;
  return (
    <main className="gal">
      <h1>捏臉 2.0：風格範例</h1>
      <p className="sub">每個臉放在淺色和深色底各一次</p>
      <div className="gal-looks" data-testid="gal-looks">
        {LOOKS.map((l) => (
          <section key={l.name} className="gal-card">
            <div className="gal-pair">
              <div className="gal-bg light">
                <BotFace face={l.face} scale={5} full />
              </div>
              <div className="gal-bg dark">
                <BotFace face={l.face} scale={5} full />
              </div>
            </div>
            <b>{l.name}</b>
            <small>
              {wornCount(l.face)} 個配件
              {l.face.pattern ? " · 花紋" : ""}
              {l.face.alpha ? ` · 透明 ${l.face.alpha}%` : ""}
            </small>
          </section>
        ))}
      </div>
      <div data-testid="gal-expr">
        <h2>眼睛</h2>
        <div className="gal-row" data-testid="gal-eyes">
          {EYES.map((e) => (
            <figure key={e}>
              <BotFace face={{ ...base, eyes: e }} scale={3} crop />
              <figcaption>{EYE_LABEL[e]}</figcaption>
            </figure>
          ))}
        </div>
        <h2>嘴巴</h2>
        <div className="gal-row">
          {MOUTHS.map((m) => (
            <figure key={m}>
              <BotFace face={{ ...base, mouth: m }} scale={3} crop />
              <figcaption>{MOUTH_LABEL[m]}</figcaption>
            </figure>
          ))}
        </div>
        <h2>每個狀態的樣子</h2>
        <div className="gal-row">
          {STATE_ROWS.map(([label, state, expr]) => (
            <figure key={state}>
              <BotFace
                face={{
                  ...hero,
                  eyes: "dot",
                  mouth: "smile",
                  expr: { [state]: expr },
                }}
                state={state}
                scale={4}
                full
              />
              <figcaption>{label}</figcaption>
            </figure>
          ))}
        </div>
      </div>
      <h2>花紋</h2>
      <div className="gal-row">
        {PATTERNS.map((p) => (
          <figure key={p}>
            <BotFace
              face={{ ...base, color: "#7fc8ff", pattern: { kind: p } }}
              scale={3}
              crop
            />
            <figcaption>{PATTERN_LABEL[p]}</figcaption>
          </figure>
        ))}
      </div>
      <h2>全部配件</h2>
      <div className="gal-row" data-testid="gal-items">
        {ITEMS.map((it) => (
          <figure key={it.id}>
            <BotFace
              face={{
                ...base,
                color: "#e6e0d6",
                worn: { [it.slot]: { item: it.id } },
              }}
              scale={3}
              full
            />
            <figcaption>
              {SLOT_LABEL[it.slot]}·{it.label}
            </figcaption>
          </figure>
        ))}
      </div>
    </main>
  );
}

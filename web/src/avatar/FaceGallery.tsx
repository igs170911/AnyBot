import { t, useT } from "../i18n";
import { BotFace } from "./BotFace";
import { EYES, type FaceData, MOUTHS, PATTERNS, wornCount } from "./face";
import { ITEMS } from "./items";
import { LOOKS } from "./looks";
import {
  eyeLabel,
  itemLabel,
  lookName,
  mouthLabel,
  patternLabel,
  slotLabel,
  stateName,
} from "./names";
import "./gallery.css";

const base: FaceData = {
  shape: "squircle",
  accessory: null,
  color: "#ffc8dd",
  eyes: "dot",
  mouth: "smile",
};

const STATE_ROWS = [
  ["idle", { eyes: "cool", mouth: "grin" }],
  ["think", { eyes: "spiral", mouth: "flat" }],
  ["type", { eyes: "sleepy", mouth: "o" }],
  ["wait", { eyes: "wide", mouth: "o" }],
  ["done", { eyes: "star", mouth: "open" }],
  ["fail", { eyes: "x", mouth: "flat" }],
] as const;

/** `#/faces`: every look, expression, pattern and item on one page, for checking the art. */
export function FaceGallery() {
  useT();
  const hero = LOOKS[0]?.face ?? base;
  return (
    <main className="gal">
      <h1>{t("avatar.gallery.title")}</h1>
      <p className="sub">{t("avatar.gallery.sub")}</p>
      <div className="gal-looks" data-testid="gal-looks">
        {LOOKS.map((l) => (
          <section key={l.id} className="gal-card">
            <div className="gal-pair">
              <div className="gal-bg light">
                <BotFace face={l.face} scale={5} full />
              </div>
              <div className="gal-bg dark">
                <BotFace face={l.face} scale={5} full />
              </div>
            </div>
            <b>{lookName(l.id)}</b>
            <small>
              {t("avatar.gallery.parts", { n: wornCount(l.face) })}
              {l.face.pattern ? t("avatar.gallery.pattern") : ""}
              {l.face.alpha
                ? t("avatar.gallery.alpha", { n: l.face.alpha })
                : ""}
            </small>
          </section>
        ))}
      </div>
      <div data-testid="gal-expr">
        <h2>{t("avatar.gallery.eyes")}</h2>
        <div className="gal-row" data-testid="gal-eyes">
          {EYES.map((e) => (
            <figure key={e}>
              <BotFace face={{ ...base, eyes: e }} scale={3} crop />
              <figcaption>{eyeLabel(e)}</figcaption>
            </figure>
          ))}
        </div>
        <h2>{t("avatar.gallery.mouths")}</h2>
        <div className="gal-row">
          {MOUTHS.map((m) => (
            <figure key={m}>
              <BotFace face={{ ...base, mouth: m }} scale={3} crop />
              <figcaption>{mouthLabel(m)}</figcaption>
            </figure>
          ))}
        </div>
        <h2>{t("avatar.gallery.states")}</h2>
        <div className="gal-row">
          {STATE_ROWS.map(([state, expr]) => (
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
              <figcaption>{stateName(state)}</figcaption>
            </figure>
          ))}
        </div>
      </div>
      <h2>{t("avatar.gallery.patterns")}</h2>
      <div className="gal-row">
        {PATTERNS.map((p) => (
          <figure key={p}>
            <BotFace
              face={{ ...base, color: "#7fc8ff", pattern: { kind: p } }}
              scale={3}
              crop
            />
            <figcaption>{patternLabel(p)}</figcaption>
          </figure>
        ))}
      </div>
      <h2>{t("avatar.gallery.items")}</h2>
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
              {t("avatar.gallery.itemLine", {
                slot: slotLabel(it.slot),
                item: itemLabel(it.id),
              })}
            </figcaption>
          </figure>
        ))}
      </div>
    </main>
  );
}

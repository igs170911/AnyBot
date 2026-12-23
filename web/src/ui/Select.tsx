import { Check, ChevronDown, ChevronsUpDown } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import { composing, isEnter, isEscape } from "../lib/ime";
import { MENU } from "./Menu";
import { SearchField } from "./SearchField";
import { usePlacement } from "./usePlacement";
import "./form.css";

export type SelectOption<T extends string> = {
  value: T;
  label: string;
  /** A picture before the words (a Bot's face). */
  lead?: ReactNode;
  /** Listed but not pickable; `note` says why. */
  disabled?: boolean;
  note?: string;
};

/**
 * Pick one from a list (never a native `<select>`). The list is placed by
 * usePlacement and wears the menu look. Keys: Up/Down move, Enter picks, Esc
 * closes, typing jumps to the next option that starts with those letters.
 * With `search` (a long list, e.g. time zones) a search box heads the list
 * and typing narrows it to the options that contain the words.
 */
export function Select<T extends string>({
  label,
  value,
  options,
  onChange,
  placeholder,
  search = false,
  soft = false,
}: {
  label: string;
  value: T;
  options: SelectOption<T>[];
  onChange: (v: T) => void;
  /** The words on the button when no option is selected. */
  placeholder?: string;
  /** A search box at the top of the list that narrows it. */
  search?: boolean;
  /** Grey and without a frame, for one that sits inside another box. */
  soft?: boolean;
}) {
  const Arrow = soft ? ChevronDown : ChevronsUpDown;
  const t = useT();
  const [q, setQ] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const pop = usePlacement(open, box, { align: "start", scroll: true });
  const current = options.find((o) => o.value === value);
  const words = q.trim().toLowerCase();
  const shown = words
    ? options.filter(
        (o) =>
          o.label.toLowerCase().includes(words) ||
          o.value.toLowerCase().includes(words),
      )
    : options;

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!(e.target instanceof Node && box.current?.contains(e.target)))
        setOpen(false);
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  const openList = () => {
    setQ("");
    setActive(
      Math.max(
        0,
        options.findIndex((o) => o.value === value),
      ),
    );
    setOpen(true);
  };
  const close = () => {
    setOpen(false);
    btn.current?.focus();
  };
  const choose = (o: SelectOption<T> | undefined) => {
    if (!o || o.disabled) return;
    onChange(o.value);
    close();
  };
  const jump = (ch: string) => {
    const now = Date.now();
    const text = (now - typed.current.at > 700 ? "" : typed.current.text) + ch;
    typed.current = { text, at: now };
    const lower = text.toLowerCase();
    const at = shown.findIndex((o) => o.label.toLowerCase().startsWith(lower));
    if (at >= 0) setActive(at);
  };
  const key = (e: React.KeyboardEvent) => {
    if (composing(e)) return;
    if (isEscape(e)) {
      e.stopPropagation();
      close();
    } else if (e.key === "ArrowDown")
      setActive((a) => Math.min(a + 1, shown.length - 1));
    else if (e.key === "ArrowUp") setActive((a) => Math.max(a - 1, 0));
    else if (isEnter(e)) choose(shown[active]);
    else if (!search && e.key.length === 1 && !e.metaKey && !e.ctrlKey)
      jump(e.key);
    else return;
    e.preventDefault();
  };

  return (
    <div className="ui-select" ref={box}>
      <button
        type="button"
        ref={btn}
        className={`ui-select-btn${soft ? " soft" : ""}`}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => (open ? setOpen(false) : openList())}
      >
        {current?.lead}
        <span>{current?.label ?? placeholder ?? ""}</span>
        <Arrow size={16} aria-hidden="true" />
      </button>
      {open ? (
        <div
          className={`${MENU} ui-select-list`}
          role="listbox"
          aria-label={label}
          tabIndex={-1}
          ref={(el) => {
            pop.current = el;
            if (!search) el?.focus();
          }}
          onKeyDown={key}
        >
          {search ? (
            <div className="ui-select-search">
              <SearchField
                label={t("ui.select.search")}
                value={q}
                onChange={(v) => {
                  setQ(v);
                  setActive(0);
                }}
                ref={(el) => el?.focus()}
              />
            </div>
          ) : null}
          {shown.map((o, i) => (
            <button
              key={o.value}
              type="button"
              role="option"
              aria-selected={o.value === value}
              disabled={o.disabled}
              className={`ui-menu-item${i === active ? " active" : ""}`}
              onMouseEnter={() => setActive(i)}
              onClick={() => choose(o)}
            >
              {o.lead}
              <span className="ui-select-text">
                <span className="ui-menu-label">{o.label}</span>
                {o.note ? (
                  <small className="ui-select-note">{o.note}</small>
                ) : null}
              </span>
              {o.value === value ? (
                <Check size={16} aria-hidden="true" />
              ) : null}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}

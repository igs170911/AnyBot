import { type ReactNode, useState } from "react";
import { Section } from "../../ui/Section";

/** What is being dragged, as the kind of its data: each column takes only what can go there. */
export type Dragged = "text/anybot-todo" | "text/anybot-running";

/**
 * One column of the board, or one block of the list on a narrow window: there an empty one is left
 * out and nothing can be dropped.
 */
export function Column(props: {
  title: string;
  /** The board, not the list. */
  wide: boolean;
  action?: ReactNode;
  /** A yellow edge: something in it waits for the person. */
  attention?: boolean;
  /** What it says when nothing is in it. */
  none: string;
  empty: boolean;
  takes?: Dragged;
  onTake?: (thread: number) => void;
  children: ReactNode;
}) {
  const { wide, empty, takes } = props;
  const [over, setOver] = useState(false);
  if (empty && !wide) return null;
  const block = (
    <Section
      look={props.attention ? "attention" : "list"}
      title={props.title}
      label={wide ? undefined : props.title}
      action={props.action}
    >
      {empty ? (
        <p className="now-none">{props.none}</p>
      ) : (
        <ul>{props.children}</ul>
      )}
    </Section>
  );
  if (!wide) return block;
  return (
    <section
      className={over ? "now-col over" : "now-col"}
      aria-label={props.title}
      onDragOver={(e) => {
        if (!takes || !e.dataTransfer.types.includes(takes)) return;
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={(e) => {
        // onto something inside it is not out of it
        const to = e.relatedTarget;
        if (!(to instanceof Node && e.currentTarget.contains(to)))
          setOver(false);
      }}
      onDrop={(e) => {
        if (!takes) return;
        e.preventDefault();
        setOver(false);
        const id = Number(e.dataTransfer.getData(takes));
        if (id > 0) props.onTake?.(id);
      }}
    >
      {block}
    </section>
  );
}

/** One piece of work in a column; with `drag`, it can be taken to another. */
export function Card(props: {
  id: number;
  drag?: Dragged;
  children: ReactNode;
}) {
  const { drag } = props;
  return (
    <li
      className={drag ? "now-card" : undefined}
      draggable={drag ? true : undefined}
      onDragStart={(e) => {
        if (!drag) return;
        e.dataTransfer.setData(drag, String(props.id));
        e.dataTransfer.effectAllowed = "move";
        // the whole card, not only the link one happened to press on
        e.dataTransfer.setDragImage(e.currentTarget, 16, 16);
      }}
    >
      {props.children}
    </li>
  );
}

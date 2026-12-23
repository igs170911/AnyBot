import type { ReactNode } from "react";
import { FoldButton } from "./FoldButton";
import { type Folds, LOOSE } from "./railState";

/** 「Bot　＋」 over the pinned Bots; its fold is that of the Bots in no section. */
export function BotHead(props: {
  folds: Folds;
  /** There are Bots in no section. */
  loose: boolean;
  /** 「＋」 */
  children: ReactNode;
}) {
  return (
    <div className="group-head bot-head">
      {props.loose ? (
        <FoldButton
          name="Bot"
          folded={props.folds.has(LOOSE)}
          onClick={() => props.folds.flip(LOOSE)}
        />
      ) : (
        <span className="group-toggle">Bot</span>
      )}
      {props.children}
    </div>
  );
}

/** What carries the video of a screen from the server to the page's `<video>`: WebRTC, or a socket on the page's own port. */

/** Why a line ended: it never got through, it broke, or the server would not (`why` says so to the person). */
export type Down =
  | { kind: "unreachable" }
  | { kind: "dropped" }
  | { kind: "refused"; why: string };

export type LineEvents = {
  /** The server said yes: what it said before does not hold any more. */
  agreed: () => void;
  /** A new picture came. */
  alive: () => void;
  /** The line ended by itself (told once). */
  down: (d: Down) => void;
};

/** An open line; `close` ends it without a word. */
export type Line = { close: () => void };

/** Which screen: a machine's, as conversation `thread` sees it. */
export type Watched = {
  machine: number;
  thread?: number;
  /** The person did not start looking just now: the line broke. */
  again?: boolean;
};

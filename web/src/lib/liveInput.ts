/** A point in the picture the person sees: `w`×`h` is the size the server gave the picture, so the server can scale it. */
export type LivePoint = { x: number; y: number; w: number; h: number };

/** One thing the person did in a live view (FR-br-14, FR-scr-15); the server turns it into mouse and keys. */
export type LiveInput =
  | ({ type: "click" } & LivePoint)
  | ({ type: "wheel"; dx: number; dy: number } & LivePoint)
  | { type: "key"; key: string }
  | { type: "text"; text: string };

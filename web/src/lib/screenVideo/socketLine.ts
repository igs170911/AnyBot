import { videoViewer } from "../screenLive";
import type { Down, Line, LineEvents, Watched } from "./line";
import { MsePlayer } from "./msePlayer";

/**
 * The video over a WebSocket on the page's own port: it gets through wherever the page itself does. Each picture is
 * told to have come, so the server never sends a slow line more than it can take.
 */
export function openSocketLine(
  el: HTMLVideoElement,
  { machine, thread, again }: Watched,
  on: LineEvents,
): Line {
  let over = false;
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(
    `${scheme}//${location.host}/api/machines/${machine}/screen/video${videoViewer(thread, again)}`,
  );
  ws.binaryType = "arraybuffer";
  let opened = false;
  const close = () => {
    over = true;
    ws.close();
    player.close();
  };
  const down = (kind: Exclude<Down["kind"], "refused">) => {
    if (over) return;
    close();
    on.down({ kind });
  };
  const player = new MsePlayer(el, () => down("unreachable"));
  /** What came before the player was open. */
  let early: Uint8Array[] = [];
  ws.onopen = () => {
    opened = true;
    on.agreed();
  };
  ws.onmessage = (e: MessageEvent<ArrayBuffer>) => {
    if (over) return;
    ws.send("1");
    // the first byte says whether it is a picture to start from; the stream says so too
    const unit = new Uint8Array(e.data, 1);
    if (player.open) {
      const now = performance.now();
      for (const u of early) player.push(u, now);
      early = [];
      player.push(unit, now);
    } else {
      early.push(unit);
    }
    if (!over) on.alive();
  };
  ws.onclose = () => down(opened ? "dropped" : "unreachable");
  return { close };
}

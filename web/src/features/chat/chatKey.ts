/**
 * The React key of the chat view. Opening a Bot first shows it with no thread
 * (while its latest one is looked up) and then with that thread; both are the
 * same view, so what was typed or sent meanwhile is not thrown away. Any other
 * change of Bot or thread is a new view.
 */
export function makeChatKey() {
  let last: { bot: number; thread?: number; key: string } | null = null;
  return (bot: number, thread?: number): string => {
    const lookupDone =
      last?.bot === bot && last.thread === undefined && thread !== undefined;
    const same = last?.bot === bot && last.thread === thread;
    const key =
      last && (lookupDone || same) ? last.key : `${bot}-${thread ?? 0}`;
    last = { bot, thread, key };
    return key;
  };
}

import { useEffect, useState } from "react";
import { api, type SearchHit } from "../../lib/api";

const WAIT_MS = 250;

export type Found = {
  /** The words this is the answer to: the last answer stays up while the next is on its way. */
  q: string;
  hits: SearchHit[] | null;
  error: string;
};
const NOTHING: Found = { q: "", hits: null, error: "" };

/** Conversations whose title or text holds the words typed, in one Bot (`only`) or in all of them. `hits` is null until there is an answer. */
export function useFound(q: string, only?: number): Found {
  const [found, setFound] = useState(NOTHING);
  const text = q.trim();
  useEffect(() => {
    if (text === "") {
      setFound(NOTHING);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      api
        .search(text, only)
        .then((hits) => alive && setFound({ q: text, hits, error: "" }))
        .catch(
          (e) =>
            alive &&
            setFound({
              q: text,
              hits: null,
              error: e instanceof Error ? e.message : "",
            }),
        );
    }, WAIT_MS);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [text, only]);
  return text === "" ? NOTHING : found;
}

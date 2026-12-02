import { useEffect, useState } from "react";
import { api } from "../../lib/api";

/** The name of each model service, for the ⋯ menu's last line. */
export function useProviderNames(): (id: number | null) => string {
  const [names, setNames] = useState<Map<number, string>>(new Map());
  useEffect(() => {
    let alive = true;
    api
      .providers()
      .then(
        (list) => alive && setNames(new Map(list.map((p) => [p.id, p.name]))),
      )
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
  return (id) => (id === null ? "" : (names.get(id) ?? ""));
}

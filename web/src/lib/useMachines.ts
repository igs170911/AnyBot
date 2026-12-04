import { useEffect, useState } from "react";
import { onServerEvent } from "./eventStream";
import { type Machine, machinesApi } from "./machinesApi";

let cache: Machine[] = [];

/** The machines the pages last heard of, to write a rule's machine as a name. */
export function machineName(ref: string): string {
  return cache.find((m) => m.ref === ref)?.name ?? ref;
}

/** The machines, loaded once and again whenever one comes, goes or is renamed. */
export function useMachines(): Machine[] {
  const [list, setList] = useState<Machine[]>(cache);
  useEffect(() => {
    let alive = true;
    const load = () =>
      machinesApi
        .list()
        .then((r) => {
          cache = r.machines;
          if (alive) setList(r.machines);
        })
        .catch(() => {});
    void load();
    const off = onServerEvent((e) => {
      if (e.kind === "machine.changed") void load();
    });
    return () => {
      alive = false;
      off();
    };
  }, []);
  return list;
}

/** What a rule's machine select offers: all, the host, and every hand (an unknown one stays as it is). */
export function machineOptions(
  list: Machine[],
  current: string,
  label: (ref: string) => string,
): { value: string; label: string }[] {
  const refs = [
    "*",
    "host",
    ...list.filter((m) => !m.is_host).map((m) => m.ref),
  ];
  if (!refs.includes(current)) refs.push(current);
  return refs.map((r) => ({ value: r, label: label(r) }));
}

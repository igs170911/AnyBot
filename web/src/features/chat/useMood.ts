import { useEffect, useRef, useState } from "react";
import type { FaceMood } from "./chatState";
import { MoodClock } from "./moodClock";

/** `raw` as the face should show it: "done" fades back to idle after a while. */
export function useMood(raw: FaceMood): FaceMood {
  const [mood, setMood] = useState<FaceMood>("idle");
  const clock = useRef<MoodClock | null>(null);
  useEffect(() => {
    const c = new MoodClock(setMood);
    clock.current = c;
    return () => c.stop();
  }, []);
  useEffect(() => clock.current?.update(raw), [raw]);
  return mood;
}

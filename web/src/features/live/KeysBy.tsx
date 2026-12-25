import { Languages } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { Segmented } from "../../ui/Segmented";

const KEY = "anybot.live.ime";

/** Whose input method makes the words typed on a live screen, remembered in this browser. */
export function useTypeThere(): [boolean, (there: boolean) => void] {
  const [there, setThere] = useState(() => {
    try {
      return localStorage.getItem(KEY) === "there";
    } catch {
      return false;
    }
  });
  const pick = (next: boolean) => {
    setThere(next);
    try {
      localStorage.setItem(KEY, next ? "there" : "here");
    } catch {
      return;
    }
  };
  return [there, pick];
}

/** Under a live screen: whose input method is used, and the switch of the one of that computer. */
export function KeysBy({
  there,
  pick,
  next,
}: {
  there: boolean;
  pick: (there: boolean) => void;
  /** That computer goes to its next input method. */
  next: () => void;
}) {
  const t = useT();
  return (
    <div className="live-ime">
      <Segmented
        label={t("threads.live.ime.label")}
        value={there ? "there" : "here"}
        options={[
          { value: "here", label: t("threads.live.ime.here") },
          { value: "there", label: t("threads.live.ime.there") },
        ]}
        onChange={(v) => pick(v === "there")}
      />
      {there ? (
        <Button variant="ghost" onClick={next}>
          <Languages size={16} aria-hidden="true" />
          {t("threads.live.ime.next")}
        </Button>
      ) : null}
    </div>
  );
}

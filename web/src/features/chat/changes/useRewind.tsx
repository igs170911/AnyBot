import { type ReactNode, useCallback, useState } from "react";
import { t } from "../../../i18n";
import { changesApi, type Rewound } from "../../../lib/api/changes";
import { Checkbox } from "../../../ui/Checkbox";
import { Dialog } from "../../../ui/Dialog";
import { reasonOf, toast } from "../../../ui/toastStore";

type Asked = { seq: number; text: string; plan: Rewound };

/**
 * 「把檔案退回到這裡」: files only the Bot changed go back at once, with 「復原」; when the person
 * changed some too, a dialog asks which of those. `back` gets the words of that message, to say them anew.
 */
export function useRewind(
  threadId: number | null,
  back: (text: string) => void,
): { rewind: (seq: number, text: string) => void; dialog: ReactNode } {
  const [asked, setAsked] = useState<Asked | null>(null);
  const close = useCallback(() => setAsked(null), []);
  const failed = (e: unknown) =>
    toast.problem(t("changes.rewindFailed", { why: reasonOf(e) }));

  const undo = (id: number, event: number) =>
    changesApi
      .undoRewind(id, event)
      .then(() => toast.done(t("changes.undone")))
      .catch((e) =>
        toast.problem(t("changes.undoFailed", { why: reasonOf(e) })),
      );

  const go = async (id: number, seq: number, text: string, also: string[]) => {
    try {
      const done = await changesApi.rewind(id, seq, also);
      const event = done.event;
      if (event === null) return toast.done(t("changes.rewindSame"));
      back(text);
      toast.undoable(
        t("changes.rewound", { n: done.files.length }),
        () => void undo(id, event),
      );
    } catch (e) {
      failed(e);
    }
  };

  const rewind = async (seq: number, text: string) => {
    if (threadId === null) return;
    try {
      const plan = await changesApi.rewindPlan(threadId, seq);
      if (plan.yours.length > 0) return setAsked({ seq, text, plan });
      if (plan.files.length === 0) return toast.done(t("changes.rewindSame"));
      await go(threadId, seq, text, []);
    } catch (e) {
      failed(e);
    }
  };

  return {
    rewind: (seq, text) => void rewind(seq, text),
    dialog:
      asked && threadId !== null ? (
        <RewindDialog
          plan={asked.plan}
          close={close}
          go={(also) => {
            close();
            void go(threadId, asked.seq, asked.text, also);
          }}
        />
      ) : null,
  };
}

function RewindDialog(props: {
  plan: Rewound;
  close: () => void;
  go: (also: string[]) => void;
}) {
  const { plan, close, go } = props;
  const [also, setAlso] = useState<string[]>([]);
  const bots = plan.files.length;
  return (
    <Dialog
      title={t("changes.rewindTitle")}
      onClose={close}
      confirm={{
        label: t("changes.rewindGo"),
        disabled: bots + also.length === 0,
        onClick: () => go(also),
      }}
    >
      <p>
        {bots > 0
          ? t("changes.rewindBot", { n: bots })
          : t("changes.rewindNoBot")}
      </p>
      <p>{t("changes.rewindYours")}</p>
      <ul className="rewind-yours">
        {plan.yours.map((path) => (
          <li key={path}>
            <Checkbox
              label={path}
              checked={also.includes(path)}
              onChange={(on) =>
                setAlso(on ? [...also, path] : also.filter((p) => p !== path))
              }
            />
            <span>{path}</span>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}

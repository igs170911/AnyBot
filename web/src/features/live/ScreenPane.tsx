import { Monitor } from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { closeLive } from "../../lib/liveStore";
import {
  type ScreenState,
  screenLiveApi,
  screenLivePath,
} from "../../lib/screenLive";
import { screenWhy } from "../../lib/screenWhy";
import { useLiveView } from "../../lib/useLiveView";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { Shot } from "./Shot";
import { Takeover } from "./Takeover";

/** 「○○ 的螢幕」: the live picture of a machine's screen, and the person's hands on it. */
export function ScreenPane({
  machine,
  name,
  switcher,
}: {
  machine: number;
  /** The machine's name until the stream says it. */
  name: string;
  switcher?: ReactNode;
}) {
  const t = useT();
  const { state, frame, send } = useLiveView<ScreenState>(
    screenLivePath(machine),
  );
  const taken = state?.taken === true;
  const shown = state?.machine || name;
  const usable = state?.screen === true && state.ready === true;
  let body: ReactNode;
  if (!state) {
    body = <EmptyState icon={Monitor} text={t("threads.live.waiting")} />;
  } else if (!state.screen) {
    body = <EmptyState icon={Monitor} text={t("threads.live.screenNone")} />;
  } else if (!state.ready) {
    body = (
      <EmptyState
        icon={Monitor}
        text={t("machines.screenNot", {
          why: screenWhy(state.code ?? "", state.params),
        })}
      />
    );
  } else if (frame) {
    body = (
      <Shot
        frame={frame}
        taken={taken}
        alt={t("threads.live.screenAlt", { machine: shown })}
        driveLabel={t("threads.live.screenDrive", { machine: shown })}
        take={() => screenLiveApi.take(machine, true)}
        send={send}
      />
    );
  } else {
    body = <EmptyState icon={Monitor} text={t("threads.live.waiting")} />;
  }
  return (
    <Drawer
      title={t("threads.live.screenTitle", { machine: shown })}
      size="wide"
      tools={switcher}
      onClose={closeLive}
      foot={
        usable && taken ? (
          <Takeover take={(on) => screenLiveApi.take(machine, on)} />
        ) : undefined
      }
    >
      {body}
    </Drawer>
  );
}

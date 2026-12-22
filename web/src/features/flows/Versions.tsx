import { History } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import { type Flow, type FlowVersion, flowsApi } from "../../lib/api/flows";
import { Dialog } from "../../ui/Dialog";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { ListRow } from "../../ui/ListRow";
import { reasonOf, toast } from "../../ui/toastStore";

/** 「版本歷史」: the kept versions; one is restored after a 「還原成這一版？」 (FR-wf-24). */
export function Versions({
  flowId,
  close,
  restored,
}: {
  flowId: number;
  close: () => void;
  restored: (f: Flow) => void;
}) {
  const t = useT();
  const [list, setList] = useState<FlowVersion[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [asking, setAsking] = useState<FlowVersion | null>(null);
  const load = useCallback(() => {
    setFailed(false);
    flowsApi
      .flowVersions(flowId)
      .then(setList)
      .catch(() => setFailed(true));
  }, [flowId]);
  useEffect(load, [load]);
  const restore = (v: FlowVersion) => {
    setAsking(null);
    flowsApi
      .restoreFlowVersion(flowId, v.id)
      .then((f) => {
        restored(f);
        toast.saved(t("flows.restored"));
        close();
      })
      .catch((e: unknown) => toast.failed(reasonOf(e)));
  };
  const now = Date.now();
  return (
    <Drawer title={t("flows.versions")} onClose={close}>
      {list?.length === 0 ? (
        <EmptyState icon={History} text={t("flows.noVersions")} />
      ) : null}
      {failed ? (
        <ErrorNote text={t("flows.versionsFailed")} retry={load} />
      ) : null}
      <div className="fl-versions">
        {(list ?? []).map((v) => (
          <ListRow
            key={v.id}
            icon={History}
            title={whenText(v.at_ms, now)}
            meta={[
              v.name,
              t(`flows.reason.${v.reason}` as "flows.reason.idle"),
            ]}
            onToggle={() => setAsking(v)}
          />
        ))}
      </div>
      {asking ? (
        <Dialog
          title={t("flows.restoreAsk")}
          onClose={() => setAsking(null)}
          confirm={{
            label: t("flows.restore"),
            onClick: () => restore(asking),
          }}
        >
          <p className="sub">{t("flows.restoreBody")}</p>
        </Dialog>
      ) : null}
    </Drawer>
  );
}

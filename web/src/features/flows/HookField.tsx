import { Copy, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { type FlowHook, flowHooksApi } from "../../lib/api/flowHooks";
import { copyText } from "../../lib/clipboard";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { FieldRow } from "../../ui/FieldRow";
import { IconButton } from "../../ui/IconButton";
import { Skeleton } from "../../ui/Skeleton";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";

/**
 * A webhook trigger's settings, as the old canvas had them (FR-wf-4): the
 * address to POST to, the password for `Authorization: Bearer`, and 換一組.
 */
export function HookField({ flowId }: { flowId: number }) {
  const t = useT();
  const [hook, setHook] = useState<FlowHook | null>(null);
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => {
    setFailed(false);
    flowHooksApi
      .hook(flowId)
      .then(setHook)
      .catch(() => setFailed(true));
  }, [flowId]);
  useEffect(load, [load]);
  if (failed) return <ErrorNote text={t("flows.hookFailed")} retry={load} />;
  if (!hook) return <Skeleton rows={2} />;
  const copy = async (text: string) => {
    if (await copyText(text)) toast.saved(t("flows.copied"));
  };
  const renew = () =>
    flowHooksApi
      .renewHook(flowId)
      .then((h) => {
        setHook(h);
        toast.saved(t("flows.hookRenewed"));
      })
      .catch((e: unknown) => toast.failed(reasonOf(e)));
  return (
    <>
      <FieldRow label={t("flows.hookUrl")} stacked>
        <div className="fl-hook-line">
          <TextField
            className="mono"
            aria-label={t("flows.hookUrl")}
            value={hook.url}
            readOnly
          />
          <IconButton
            icon={Copy}
            label={t("flows.copyUrl")}
            onClick={() => void copy(hook.url)}
          />
        </div>
      </FieldRow>
      <FieldRow label={t("flows.hookToken")} stacked>
        <div className="fl-hook-line">
          <TextField
            className="mono"
            aria-label={t("flows.hookToken")}
            value={hook.token}
            readOnly
          />
          <IconButton
            icon={Copy}
            label={t("flows.copyToken")}
            onClick={() => void copy(hook.token)}
          />
        </div>
      </FieldRow>
      <Button onClick={() => void renew()}>
        <RefreshCw size={16} aria-hidden="true" />
        {t("flows.hookRenew")}
      </Button>
    </>
  );
}

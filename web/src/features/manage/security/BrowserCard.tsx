import { Globe, Pencil, Plus } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type Bot } from "../../../lib/api";
import { type BrowserOverview, browserApi } from "../../../lib/browserApi";
import { onServerEvent } from "../../../lib/eventStream";
import { Button } from "../../../ui/Button";
import { Disclosure } from "../../../ui/Disclosure";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { AssignDialog, NewProfileDialog } from "./BrowserDialogs";
import { BrowserSettings } from "./BrowserSettings";
import { PersonChrome } from "./PersonChrome";

/** 管理 › 安全 › 瀏覽器: profiles (where logins are kept), who may use them, and the settings. */
export function BrowserCard() {
  const t = useT();
  const [data, setData] = useState<BrowserOverview | null>(null);
  const [bots, setBots] = useState<Bot[]>([]);
  const [failed, setFailed] = useState(false);
  const [adding, setAdding] = useState(false);
  const [assigning, setAssigning] = useState<number | null>(null);
  const load = useCallback(() => {
    browserApi
      .overview()
      .then((d) => {
        setData(d);
        setFailed(false);
      })
      .catch(() => setFailed(true));
    api
      .bots()
      .then(setBots)
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    load();
    // another tab added a profile or gave one to other Bots
    return onServerEvent((e) => e.kind === "browser.profile" && load());
  }, [load]);
  const done = () => {
    setAdding(false);
    setAssigning(null);
    load();
  };
  const assigned = data?.profiles.find((p) => p.id === assigning);
  return (
    <Section
      title={t("security.browser.title")}
      hint={
        data?.headless === "no_screen"
          ? t("security.browser.headlessNoScreen")
          : undefined
      }
      action={
        <Button size="sm" onClick={() => setAdding(true)}>
          <Plus size={16} aria-hidden="true" />
          {t("security.browser.add")}
        </Button>
      }
    >
      {failed ? (
        <ErrorNote text={t("security.browser.loadFailed")} retry={load} />
      ) : null}
      {!data && !failed ? <Skeleton rows={2} /> : null}
      {data && !data.available ? (
        <ErrorNote text={t("security.browser.noBrowser")} />
      ) : null}
      {data?.blocked === "userns_blocked" ? (
        <ErrorNote text={t("security.browser.usernsBlocked")} />
      ) : null}
      {typeof data?.person_chrome === "boolean" ? (
        <PersonChrome on={data.person_chrome} />
      ) : null}
      {data?.profiles.map((p) => {
        const names = p.bots
          .map((id) => bots.find((b) => b.id === id)?.name)
          .filter((n): n is string => Boolean(n));
        return (
          <ListRow
            key={p.id}
            icon={Globe}
            title={p.name}
            meta={[
              names.length > 0
                ? t("security.browser.usedBy", {
                    names: names.join(t("security.join")),
                  })
                : t("security.browser.unused"),
            ]}
            actions={
              <RowActions
                primary={{
                  icon: Pencil,
                  label: t("security.browser.assign"),
                  onClick: () => setAssigning(p.id),
                }}
              />
            }
          />
        );
      })}
      <Disclosure title={t("security.browser.advanced")}>
        <BrowserSettings />
      </Disclosure>
      {adding ? (
        <NewProfileDialog onClose={() => setAdding(false)} onDone={done} />
      ) : null}
      {assigned ? (
        <AssignDialog
          profile={assigned}
          bots={bots}
          onClose={() => setAssigning(null)}
          onDone={done}
        />
      ) : null}
    </Section>
  );
}

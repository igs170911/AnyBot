import { useT } from "../../i18n";
import { MANAGE_PLACES, PAGES, type Place } from "../../lib/places";
import { useUpdateAvailable } from "../../lib/updateDot";
import { Dot } from "../../ui/Dot";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { Section } from "../../ui/Section";

/** The phone's own tabs lead there already. */
const TABS = ["now", "outputs"];

/** 「更多」 on a phone: every page that has no tab of its own, one tap away. */
export function MorePage() {
  const t = useT();
  const update = useUpdateAvailable();
  const rows = (places: Place[]) => (
    <div>
      {places.map(({ id, label, Icon, href }) => (
        <ListRow
          key={id}
          icon={Icon}
          title={t(label)}
          href={href}
          status={
            id === "system" && update ? (
              <Dot label={t("update.dot")} />
            ) : undefined
          }
        />
      ))}
    </div>
  );
  return (
    <Page title={t("shell.phone.more")}>
      <Section title={t("shell.phone.pages")}>
        {rows(PAGES.filter((p) => !TABS.includes(p.id)))}
      </Section>
      <Section title={t("shell.manage")}>{rows(MANAGE_PLACES)}</Section>
    </Page>
  );
}

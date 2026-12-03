import { SlidersHorizontal } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useT } from "../i18n";
import { Button } from "./Button";
import { useMedia } from "./useMedia";
import "./form.css";

/**
 * The row under a page header: `selects` (Select filters) at the left, the
 * `search` filling the rest, `tools` (icon buttons) at the far right. On a phone
 * the selects fold into one 「篩選」 button.
 */
export function FilterBar({
  selects,
  search,
  tools,
}: {
  selects?: ReactNode;
  search?: ReactNode;
  tools?: ReactNode;
}) {
  const t = useT();
  const phone = useMedia("(max-width: 640px)");
  const [open, setOpen] = useState(false);
  return (
    <div className="ui-filter-bar">
      <div className="ui-filter-main">
        {phone && selects ? (
          <Button size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>
            <SlidersHorizontal size={16} aria-hidden="true" />
            {t("common.filter")}
          </Button>
        ) : (
          selects
        )}
        <div className="ui-filter-search">{search}</div>
        {tools}
      </div>
      {phone && open ? <div className="ui-filter-fold">{selects}</div> : null}
    </div>
  );
}

import { ChevronLeft, ChevronRight } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { pageNumbers } from "./flowSummary";

/** Standard pagination bar for the workflow overview and phone list. */
export function FlowPager({
  page,
  pageSize,
  total,
  onChange,
}: {
  page: number;
  pageSize: number;
  total: number;
  onChange: (next: number) => void;
}) {
  const t = useT();
  const pages = Math.max(1, Math.ceil(total / Math.max(1, pageSize)));
  if (pages <= 1) return null;
  const nums = pageNumbers(page, pages);
  return (
    <nav
      className="fl-pager"
      aria-label={t("flows.overview.pageInfo", { page, pages, total })}
    >
      <span className="fl-pager-info">
        {t("flows.overview.pageInfo", { page, pages, total })}
      </span>
      <div className="fl-pager-btns">
        <IconButton
          icon={ChevronLeft}
          label={t("flows.overview.prevPage")}
          disabled={page <= 1}
          onClick={() => onChange(page - 1)}
        />
        {nums.map((n, idx) =>
          n === "gap" ? (
            <span
              key={`gap-${nums[idx - 1]}`}
              className="fl-pager-gap"
              aria-hidden="true"
            >
              …
            </span>
          ) : (
            <Button
              key={n}
              size="sm"
              variant={n === page ? "primary" : "ghost"}
              aria-current={n === page ? "page" : undefined}
              onClick={() => onChange(n)}
            >
              {n}
            </Button>
          ),
        )}
        <IconButton
          icon={ChevronRight}
          label={t("flows.overview.nextPage")}
          disabled={page >= pages}
          onClick={() => onChange(page + 1)}
        />
      </div>
    </nav>
  );
}

import { ChevronDown, ChevronRight } from "lucide-react";
import type { ComponentProps } from "react";
import { RowButton } from "../../ui/RowButton";

/**
 * The title of a part of the Bot list; a click folds the part. The arrow shows under the pointer and
 * while folded; where nothing hovers, always.
 */
export function FoldButton({
  name,
  folded,
  ...rest
}: Omit<ComponentProps<"button">, "name"> & { name: string; folded: boolean }) {
  const Chevron = folded ? ChevronRight : ChevronDown;
  return (
    <RowButton className="group-toggle" aria-expanded={!folded} {...rest}>
      <span className="rail-label">{name}</span>
      <Chevron size={14} aria-hidden="true" />
    </RowButton>
  );
}

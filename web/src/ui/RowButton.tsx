import type { ComponentProps } from "react";
import "./ui.css";

/**
 * A button with no look of its own: a whole row, tile, chip or breadcrumb that
 * is the click target. The caller's CSS lays it out; use Button or IconButton
 * for anything that should look like a button.
 */
export function RowButton({
  className,
  type = "button",
  ...rest
}: ComponentProps<"button">) {
  return (
    <button
      type={type}
      className={`row-btn${className ? ` ${className}` : ""}`}
      {...rest}
    />
  );
}

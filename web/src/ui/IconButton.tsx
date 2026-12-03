import type { LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes } from "react";
import "./ui.css";

/** A button that is only an icon: the label is both its name and its tooltip. */
export function IconButton({
  icon: Icon,
  label,
  className,
  type = "button",
  ...rest
}: Omit<ButtonHTMLAttributes<HTMLButtonElement>, "aria-label" | "title"> & {
  icon: LucideIcon;
  label: string;
}) {
  return (
    <button
      type={type}
      className={`icon-btn${className ? ` ${className}` : ""}`}
      aria-label={label}
      title={label}
      {...rest}
    >
      <Icon size={16} aria-hidden="true" />
    </button>
  );
}

import type { ComponentProps } from "react";
import "./form.css";

/** A slider (hue, opacity…): the one `<input type="range">`; give it an `aria-label`. */
export function Slider({
  className,
  ...rest
}: Omit<ComponentProps<"input">, "type">) {
  return (
    <input
      type="range"
      className={`ui-slider${className ? ` ${className}` : ""}`}
      {...rest}
    />
  );
}

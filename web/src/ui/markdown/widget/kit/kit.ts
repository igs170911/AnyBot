/** The widget kit as the widget page runs it: its styles and its script (each part copied in as source text). */

import { kitBase } from "./base";
import { kitChart } from "./chart";
import { kitExtras } from "./extras";
import { kitFields } from "./fields";
import { kitInteractive } from "./interactive";
import { kitParts } from "./parts";
import { kitReport } from "./report";

export { KIT_CSS } from "./css";

/** The kit's parts, in the order they must run (the base first: the others use what it installs). */
export const KIT_PARTS: ((win: Window) => void)[] = [
  kitBase,
  kitParts,
  kitInteractive,
  kitChart,
  kitFields,
  kitExtras,
  kitReport,
];

/** The script that installs the kit in a widget page. */
export const KIT_SCRIPT = KIT_PARTS.map(
  (f) => `(${f.toString()})(window);`,
).join("\n");

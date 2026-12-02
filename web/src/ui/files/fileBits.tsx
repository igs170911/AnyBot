import {
  Check,
  CheckCheck,
  File,
  FileCode,
  FileText,
  Image,
  Music,
  Table2,
} from "lucide-react";
import type { ComponentType } from "react";
import type { FileKind } from "../../lib/activityApi";

const ICONS: Record<FileKind, ComponentType<{ size?: number }>> = {
  image: Image,
  doc: FileText,
  sheet: Table2,
  code: FileCode,
  media: Music,
  other: File,
};

/** The icon of a kind of file. */
export function KindIcon({ kind, size = 18 }: { kind: string; size?: number }) {
  const Icon = ICONS[kind as FileKind] ?? File;
  return <Icon size={size} />;
}

/** ✓ put in the chat, ✓✓ opened or downloaded on some device. */
export function Ticks({ viewed }: { viewed: boolean }) {
  const Icon = viewed ? CheckCheck : Check;
  return <Icon size={14} data-viewed={viewed} />;
}

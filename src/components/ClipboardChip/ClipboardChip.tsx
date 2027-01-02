import { useClipboardStore } from "@/stores/use-clipboard-store";
import ClipboardChipShown from "./ClipboardChipShown";

interface Props {
  /** The phone's top bar: the glyph and the count only. */
  compact?: boolean;
}

/** The top bar's sign of a pending cut or copy; nothing while the clipboard is empty. */
export default function ClipboardChip({ compact = false }: Props) {
  const operation = useClipboardStore((s) => s.clipboard?.operation);
  return operation === undefined ? null : <ClipboardChipShown key={operation} operation={operation} compact={compact} />;
}

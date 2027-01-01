import { useClipboardStore } from "@/stores/use-clipboard-store";
import CutChipShown from "./CutChipShown";

interface Props {
  /** The phone's top bar: the scissors and the count only. */
  compact?: boolean;
}

/** The top bar's sign of a pending cut; nothing while nothing is cut. */
export default function CutChip({ compact = false }: Props) {
  const isCut = useClipboardStore((s) => s.clipboard?.operation === "cut");
  return isCut ? <CutChipShown compact={compact} /> : null;
}

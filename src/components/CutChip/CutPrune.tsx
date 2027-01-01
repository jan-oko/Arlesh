import { useCutNodes } from "@/hooks/use-cut-nodes";
import { useClipboardStore } from "@/stores/use-clipboard-store";

function Pruning() {
  useCutNodes();
  return null;
}

/**
 * Stands in for the chip where there is no top bar (full screen), so a cut whose nodes are deleted
 * still ends and does not leave an Escape with nothing to cancel.
 */
export default function CutPrune() {
  const isCut = useClipboardStore((s) => s.clipboard?.operation === "cut");
  return isCut ? <Pruning /> : null;
}

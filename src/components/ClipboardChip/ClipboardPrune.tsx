import { useClipboardNodes } from "@/hooks/use-clipboard-nodes";
import { useClipboardStore } from "@/stores/use-clipboard-store";

function Pruning() {
  useClipboardNodes();
  return null;
}

/**
 * Stands in for the chip where there is no top bar (full screen), so a cut or copy whose nodes are
 * deleted still ends and does not leave an Escape with nothing to clear.
 */
export default function ClipboardPrune() {
  const isHeld = useClipboardStore((s) => s.clipboard !== null);
  return isHeld ? <Pruning /> : null;
}

import { useClipboardStore } from "@/stores/use-clipboard-store";
import type { Clipboard } from "@/stores/use-clipboard-store";

/**
 * A pasted cut ends as its nodes move, ahead of the server. The Replica may still take the move
 * back (the server refused it, or could not be reached), and the cut then comes back with it.
 */
let pasted: Clipboard | null = null;

export function rememberCutPaste(cut: Clipboard): void {
  pasted = cut;
}

export function forgetCutPaste(): void {
  pasted = null;
}

/**
 * Restores the last pasted cut when `nodes` (the board's ids of the nodes whose writes were lost)
 * name one of its nodes, and nothing has been cut or copied since.
 */
export function restoreDroppedCut(nodes: readonly string[]): void {
  const { clipboard, setClipboard } = useClipboardStore.getState();
  if (pasted === null || clipboard !== null) return;
  // A view names a node by its kind and the board's id: `task-<id>`.
  const lost = pasted.nodeIds.some((id) => nodes.some((node) => id === node || id.endsWith(`-${node}`)));
  if (!lost) return;
  setClipboard(pasted);
  forgetCutPaste();
}

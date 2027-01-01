// Escape and a pending cut: the first Escape cancels the cut, the next one deselects.
//
// A modal or a rename never gets here, since it takes the keyboard off the view's bindings. An open
// menu or popover that leaves them on is seen in the document, and the press is left to it.

import type { Binding } from "@/utils/hotkeys/chord";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { inInertPanel } from "@/utils/inert-panel";

/** What opens over a view and closes on Escape by itself. */
const OVERLAY_SELECTOR = '[role="dialog"], [role="menu"], [role="listbox"]';

function isCutPending(): boolean {
  return useClipboardStore.getState().clipboard?.operation === "cut";
}

function isOverlayOpen(): boolean {
  return Array.from(document.querySelectorAll<HTMLElement>(OVERLAY_SELECTOR))
    .some((overlay) => !inInertPanel(overlay));
}

/** A view's deselect bindings, cancelling a pending cut before they deselect. */
export function cancellingCutFirst<Ctx>(bindings: readonly Binding<Ctx>[]): readonly Binding<Ctx>[] {
  return bindings.map((binding) => ({
    ...binding,
    when: (context: Ctx) => isCutPending() || binding.when === undefined || binding.when(context),
    run: (context: Ctx) => {
      if (!isCutPending()) { binding.run(context); return; }
      if (!isOverlayOpen()) useClipboardStore.getState().setClipboard(null);
    },
  }));
}

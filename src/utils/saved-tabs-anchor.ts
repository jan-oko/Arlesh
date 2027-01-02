import type { SurfaceAnchor } from "@/stores/use-saved-tabs-ui-store";

const GAP_PX = 4;

/**
 * Where the saved-tabs surfaces hang: under the bookmark button, or `null` — centred at the top of
 * the view — when no button is drawn (the strip hidden by `F11`, the phone layout).
 */
export function savedTabsAnchor(): SurfaceAnchor | null {
  const rect = document.querySelector("[data-saved-tabs-button]")?.getBoundingClientRect();
  return rect === undefined ? null : { x: rect.left, y: rect.bottom + GAP_PX };
}

/** Marks a panel of the tab canvas that is not the view in use. */
export const INERT_PANEL_ATTRIBUTE = "data-tab-inert";

/**
 * Whether `element` is drawn in a panel beside the view in use. A search of the whole document skips
 * those: two tabs may draw the same node.
 */
export function inInertPanel(element: Element): boolean {
  return element.closest(`[${INERT_PANEL_ATTRIBUTE}]`) !== null;
}

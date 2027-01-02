import type { SavedContent } from "@/utils/saved-tab-setup";

/**
 * A **Saved Tab** (ADR 0023): a named tab setup to reopen, shared between devices. The board
 * carries the list.
 */
export interface SavedTab extends SavedContent {
  /** The id the saving window chose. */
  id: string;
  /** Its place in the user's order, ties broken by id. */
  position: number;
  /** When it was saved (ISO, local time). */
  created_at: string;
}

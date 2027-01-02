import { invoke } from "./gesture";
import type { RowId } from "@/api/node-id";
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

/** A tab to save, or a deleted one to restore at the position it had. */
export interface CreateSavedTabRequest extends SavedContent {
  /** Chosen here; one that is already saved writes nothing. */
  id: RowId;
  /** Omitted, the tab goes last. */
  position?: number;
}

/** What a Saved Tab is to hold, and what the caller expects to overwrite. */
export interface UpdateSavedTabRequest extends SavedContent {
  /** The write is refused (`changed_since`) if the tab no longer holds this. */
  expected?: SavedContent;
}

/** The rows a Saved Tab was dropped between, either omitted at an end. */
export interface MoveSavedTabRequest {
  after?: RowId;
  before?: RowId;
}

export function createSavedTab(request: CreateSavedTabRequest): Promise<SavedTab> {
  return invoke<SavedTab>("create_saved_tab", { request });
}

export function updateSavedTab(id: RowId, request: UpdateSavedTabRequest): Promise<SavedTab> {
  return invoke<SavedTab>("update_saved_tab", { id, request });
}

export function deleteSavedTab(id: RowId): Promise<void> {
  return invoke("delete_saved_tab", { id });
}

export function moveSavedTab(id: RowId, request: MoveSavedTabRequest): Promise<void> {
  return invoke("move_saved_tab", { id, request });
}

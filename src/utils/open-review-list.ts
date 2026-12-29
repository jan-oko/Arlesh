import { openListOption } from "@/utils/open-list-option";
import type { ListOpening } from "@/utils/open-list-option";

/** What a notification of an agent's question names: the Task holding it, and the wait itself. */
export interface NotifiedQuestion {
  task: string | null;
  wait: string | null;
}

/**
 * Opens the List View on the Review preset for a clicked or tapped notification of an agent's
 * question: the Task's row is selected and the wait's own answer box is scrolled into view, and on
 * the desktop focused as `Q` would (on the phone it is not, so the keyboard does not rise on
 * opening). A question already answered or gone is simply not drawn: the list still opens, the
 * Task selected if it is still a row and no box focused.
 */
export function openReviewList(question: NotifiedQuestion, opening: ListOpening): void {
  const stores = openListOption("review", opening);
  if (question.task === null) return;
  const wait = question.wait === null ? undefined : { id: question.wait, focus: opening === "tab" };
  stores.mindmap.getState().requestSelection(question.task, wait);
}

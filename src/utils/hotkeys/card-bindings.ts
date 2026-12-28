import type { Binding } from "./chord";
import { LIST_COMMITMENT_BINDINGS, type ListCommitmentContext } from "./list/commitment";
import { LIST_DEPENDENCY_BINDINGS, type ListDependencyContext } from "./list/dependency";
import { LIST_EDITOR_BINDINGS, type ListEditorContext } from "./list/editor";
import { LIST_EXPECTATION_BINDINGS, type ListExpectationContext } from "./list/expectation";
import { LIST_FLAGS_BINDINGS, type ListFlagsContext } from "./list/flags";
import { LIST_HISTORY_BINDINGS, type ListHistoryContext } from "./list/history";
import { LIST_PLAN_BINDINGS, type ListPlanContext } from "./list/plan";
import { LIST_STATUS_BINDINGS, type ListStatusContext } from "./list/status";

/** What the `Alt+S` card's bindings act on: the card's node, as the views' one selected row. */
export interface CardContext extends
  ListCommitmentContext,
  ListDependencyContext,
  ListEditorContext,
  ListExpectationContext,
  ListFlagsContext,
  ListHistoryContext,
  ListPlanContext,
  ListStatusContext {
  /** `Enter` on a node the list draws no row for: a Goal, or a kind with nothing to step. */
  onStepOther: (id: string) => void;
}

/** The List View's create keys and presets, which need a place in a tree or a list. */
const NOT_ON_CARD: ReadonlySet<string> = new Set(["listView.createExpectation", "listView.preset.expectations"]);

/**
 * `Enter` on a Goal, which toggles achieved as on the Mindmap, and on a Project, Domain, Tag and so
 * on, which says there is nothing to step. Complementary to the three list `Enter` bindings.
 */
const STEP_OTHER: Binding<CardContext> = {
  id: "card.stepOther", section: "listView", chord: { code: "Enter" },
  labelKey: "cycleRowStatus", hidden: true,
  when: (c) => c.selectedRowId !== null && c.selectedTaskId === null
    && c.selectedCommitmentId === null && c.selectedExpectationId === null,
  run: (c) => { if (c.selectedRowId !== null) c.onStepOther(c.selectedRowId); },
};

/**
 * The keys the `Alt+S` card takes: the views' keys for a selected node, borrowed from the List
 * View's modules so the card cannot drift from the views. Keys that depend on a place in a tree,
 * list or canvas are not taken (create, clipboard, arrows, collapse, zoom, delete). `Escape` is the
 * modal's own.
 */
export const CARD_BINDINGS: readonly Binding<CardContext>[] = [
  ...LIST_STATUS_BINDINGS,
  ...LIST_COMMITMENT_BINDINGS,
  ...LIST_EXPECTATION_BINDINGS.filter((binding) => !NOT_ON_CARD.has(binding.id)),
  STEP_OTHER,
  ...LIST_EDITOR_BINDINGS,
  ...LIST_FLAGS_BINDINGS,
  ...LIST_PLAN_BINDINGS,
  ...LIST_DEPENDENCY_BINDINGS,
  ...LIST_HISTORY_BINDINGS,
];

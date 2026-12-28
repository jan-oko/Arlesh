import { useHotkeys } from "@/hooks/use-hotkeys";
import { useTaskBacklog } from "@/hooks/use-task-backlog";
import { useTaskAgentic } from "@/hooks/use-task-agentic";
import { useTaskAsynchronous } from "@/hooks/use-task-asynchronous";
import { useTaskCompound } from "@/hooks/use-task-compound";
import { useCommitmentVerdict } from "@/hooks/use-commitment-verdict";
import { useQuickPlan } from "@/hooks/use-quick-plan";
import { useQuickDependency } from "@/hooks/use-quick-dependency";
import { useOpenAsyncTemplate } from "@/hooks/use-open-async-template";
import { useUndo } from "@/hooks/use-undo";
import type { EditorModalState } from "@/components/MindmapView/use-node-editor";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { CARD_BINDINGS } from "@/utils/hotkeys/card-bindings";
import { findNode } from "@/utils/mindmap-tree";
import type { MindmapNode } from "@/utils/tree-layout";

interface Options {
  tree: MindmapNode;
  node: MindmapNode;
  settle: () => Promise<void>;
  /** An editor or a prompt of the caller's is over the card: it has the keyboard. */
  covered: boolean;
  onStep: (nodeId: string) => void;
  onToggleStarted: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  setEditorModal: (state: EditorModalState | null) => void;
}

/**
 * The `Alt+S` card's keyboard: the views' actions on a selected node, run on the card's node by the
 * views' own hooks. Returns what those hooks ask to have drawn over the card.
 */
export function useCardKeys({
  tree, node, settle, covered, onStep, onToggleStarted, onOpenEditor, setEditorModal,
}: Options) {
  const showToast = useMindmapStore((s) => s.showToast);
  const find = (id: string) => findNode(tree, id);
  const backlog = useTaskBacklog({ findNode: find, settle, showToast });
  const { toggleAgentic } = useTaskAgentic({ findNode: find, settle, showToast });
  const { toggleAsynchronous } = useTaskAsynchronous({ findNode: find, settle, showToast });
  const { toggleCompound } = useTaskCompound({ findNode: find, settle, showToast });
  const quickPlan = useQuickPlan({ findNode: find, settle, showToast });
  const quickDependency = useQuickDependency({ tree, findNode: find, settle, showToast });
  const bindWait = useOpenAsyncTemplate(tree, setEditorModal);
  const { markBroken } = useCommitmentVerdict({ findNode: find, showToast });
  const { onUndo, onRedo } = useUndo({ settle, showToast });

  const isCovered = covered || backlog.planPrompt !== null
    || quickPlan.target !== null || quickDependency.target !== null;
  const idOf = (kind: MindmapNode["kind"]) => (node.kind === kind ? node.id : null);

  useHotkeys(CARD_BINDINGS, {
    selectedTaskId: idOf("task"),
    selectedCommitmentId: idOf("commitment"),
    selectedExpectationId: idOf("expectation"),
    selectedRowId: node.id,
    // Blocked work is refused by the handlers, out loud, rather than by a guard that goes quiet.
    isSelectedBlocked: false,
    onCycleStatus: onStep,
    onCycleVerdict: onStep,
    onToggleRelease: onStep,
    onStepOther: onStep,
    onToggleStarted,
    onMarkBroken: markBroken,
    onOpenEditor,
    onBindWait: bindWait,
    // Never dispatched: the card's table leaves out the bindings that read these.
    onSetExpectationsPreset: () => {},
    onCreateExpectation: () => {},
    onToggleBacklog: backlog.toggleBacklog,
    onToggleAgentic: toggleAgentic,
    onToggleAsynchronous: toggleAsynchronous,
    onToggleCompound: toggleCompound,
    onQuickPlan: quickPlan.open,
    onQuickDependency: quickDependency.open,
    onUndo,
    onRedo,
  }, !isCovered);

  return { isCovered, backlog, quickPlan, quickDependency };
}

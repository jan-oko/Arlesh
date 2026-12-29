import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchableNodes } from "@/hooks/use-searchable-nodes";
import { currentNodeNow, useDrawnNode } from "@/hooks/use-drawn-node";
import { useResultCycle } from "@/hooks/use-result-cycle";
import { useNodeEditor } from "@/components/MindmapView/use-node-editor";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { findNode } from "@/utils/mindmap-tree";
import { hasNodeEditor } from "@/utils/node-meta";
import { stateSignature } from "@/utils/state-signature";
import type { MindmapNode } from "@/utils/tree-layout";
import NodeSearchModal from "@/components/NodeSearchModal/NodeSearchModal";
import NodeEditorModals from "@/components/NodeEditorModals/NodeEditorModals";
import UnfinishedChildrenModal from "@/components/UnfinishedChildrenModal/UnfinishedChildrenModal";
import NodeCardModal from "./NodeCardModal";
import CardToast from "./CardToast";

interface Props {
  tree: MindmapNode;
  allTasksAndGoals: MindmapNode[];
  settle: () => Promise<void>;
  onSelect: (nodeId: string) => void;
}

/** The node `Alt+Enter` last acted on, and what it read before — the card toast shows it once that
 * has changed, so a press that was refused or rolled back shows none. */
interface Press {
  nodeId: string;
  before: string;
  count: number;
}

/** The search, the card over it, the editor either one opens, and the card toast. */
export default function SearchSession({ tree, allTasksAndGoals, settle, onSelect }: Props) {
  const { t } = useTranslation("stepsView");
  const searchOpen = useMindmapStore((s) => s.searchOpen);
  const closeSearch = useMindmapStore((s) => s.closeSearch);
  const showToast = useMindmapStore((s) => s.showToast);
  const searchableNodes = useSearchableNodes(tree);
  const editor = useNodeEditor({ tree, allTasksAndGoals, settle });
  const { setEditorModal } = editor;
  const { cycle, start, occurrencePrompt, confirmOccurrence, cancelOccurrence } = useResultCycle(tree);
  const [cardId, setCardId] = useState<string | null>(null);
  const [press, setPress] = useState<Press | null>(null);

  const cardNode = useDrawnNode(cardId === null ? undefined : findNode(tree, cardId));
  const pressed = useDrawnNode(press === null ? undefined : findNode(tree, press.nodeId));
  const changed = press !== null && pressed !== undefined && stateSignature(pressed) !== press.before;
  const dismissPress = useCallback(() => setPress(null), []);

  function cycleFromSearch(nodeId: string) {
    const node = currentNodeNow(findNode(tree, nodeId));
    if (node === undefined) return;
    const asked = cycle(nodeId);
    setPress((last) => (asked ? { nodeId, before: stateSignature(node), count: (last?.count ?? 0) + 1 } : null));
  }

  function showCard(nodeId: string) {
    // The card shows its own changes: no card toast while it is open.
    setPress(null);
    setCardId(nodeId);
  }

  /** Every row opens its own kind's editor over what is up; an Aspect has none, and says so. */
  function openEditor(nodeId: string) {
    const node = findNode(tree, nodeId);
    if (node === undefined) return;
    if (!hasNodeEditor(node)) {
      showToast({ nodeId, message: t("refusedNoEditor", { title: node.title }) });
      return;
    }
    setEditorModal({ nodeId, node });
  }

  return (
    <>
      {searchOpen && (
        <NodeSearchModal
          nodes={searchableNodes}
          nodeOf={(id) => currentNodeNow(findNode(tree, id))}
          onSelect={onSelect}
          onCycle={cycleFromSearch}
          onEdit={openEditor}
          onShowCard={showCard}
          covered={cardNode !== undefined || editor.editorModal !== null || occurrencePrompt !== null}
          onClose={() => { setCardId(null); closeSearch(); }}
        />
      )}
      {searchOpen && cardNode !== undefined && (
        <NodeCardModal
          tree={tree}
          node={cardNode}
          answers={editor.answers}
          settle={settle}
          covered={editor.editorModal !== null || occurrencePrompt !== null}
          onStep={cycle}
          onToggleStarted={start}
          onOpenEditor={openEditor}
          setEditorModal={setEditorModal}
          onClose={() => setCardId(null)}
        />
      )}
      <NodeEditorModals tree={tree} editor={editor} />
      {occurrencePrompt !== null && (
        <UnfinishedChildrenModal prompt={occurrencePrompt} onConfirm={confirmOccurrence} onCancel={cancelOccurrence} />
      )}
      {changed && <CardToast key={press.count} node={pressed} onDismiss={dismissPress} />}
    </>
  );
}

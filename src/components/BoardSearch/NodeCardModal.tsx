import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useInputCapture } from "@/hooks/use-input-capture";
import { useCardKeys } from "@/hooks/use-card-keys";
import type { AnswerActions } from "@/hooks/use-answer-drafts";
import type { EditorModalState } from "@/components/MindmapView/use-node-editor";
import QuickPlanPicker from "@/components/QuickPlanPicker/QuickPlanPicker";
import QuickDependencyPicker from "@/components/QuickDependencyPicker/QuickDependencyPicker";
import BacklogConfirmModal from "@/components/BacklogConfirmModal/BacklogConfirmModal";
import type { MindmapNode } from "@/utils/tree-layout";
import NodeCard from "./NodeCard";
import styles from "./NodeCardModal.module.css";

/** Marks the card for the quick pickers to open at; the views behind have their own marks. */
const ANCHOR_ATTRIBUTE = "data-card-id";

interface Props {
  tree: MindmapNode;
  node: MindmapNode;
  answers: AnswerActions;
  settle: () => Promise<void>;
  /** An editor or a prompt is open over the card: it has the keyboard until it closes. */
  covered: boolean;
  onStep: (nodeId: string) => void;
  onToggleStarted: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  setEditorModal: (state: EditorModalState | null) => void;
  onClose: () => void;
}

/**
 * `Alt+S` in the node search: the highlighted node as a live card, over the search. It takes the
 * views' keys for a selected node (`utils/hotkeys/card-bindings.ts`).
 */
export default function NodeCardModal({ node, answers, onClose, ...keys }: Props) {
  const { tree, onStep, onOpenEditor } = keys;
  useInputCapture();
  const { t } = useTranslation("common");
  const dialogRef = useRef<HTMLDivElement>(null);
  // A press that began while something was over the card ends that, and does not close the card.
  const pressedCovered = useRef(false);
  const { isCovered, backlog, quickPlan, quickDependency } = useCardKeys({ node, ...keys });

  useEffect(() => {
    if (!isCovered) dialogRef.current?.focus();
  }, [isCovered]);

  function handleKeyDown(event: React.KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    onClose();
  }

  return (
    <>
      <div
        className={styles.overlay}
        data-card-overlay=""
        onMouseDown={() => { pressedCovered.current = isCovered; }}
        onClick={() => { if (!pressedCovered.current) onClose(); }}
      >
        <div
          ref={dialogRef}
          className={styles.modal}
          role="dialog"
          aria-label={t("nodeCardLabel", { title: node.title })}
          tabIndex={-1}
          {...{ [ANCHOR_ATTRIBUTE]: node.id }}
          onClick={(event) => event.stopPropagation()}
          onKeyDown={handleKeyDown}
        >
          <NodeCard tree={tree} node={node} answers={answers} onStep={onStep} onOpenEditor={onOpenEditor} />
        </div>
      </div>
      <div className={styles.pickers}>
        {quickPlan.target !== null && (
          <QuickPlanPicker
            target={quickPlan.target}
            anchorAttribute={ANCHOR_ATTRIBUTE}
            onApply={(plan) => void quickPlan.apply(plan)}
            onClose={quickPlan.close}
          />
        )}
        {quickDependency.target !== null && (
          <QuickDependencyPicker
            target={quickDependency.target}
            anchorAttribute={ANCHOR_ATTRIBUTE}
            onPick={(candidate) => void quickDependency.apply(candidate)}
            onClose={quickDependency.close}
          />
        )}
      </div>
      {backlog.planPrompt !== null && (
        <BacklogConfirmModal prompt={backlog.planPrompt} onConfirm={backlog.confirmClearPlan} onCancel={backlog.cancelPlanPrompt} />
      )}
    </>
  );
}

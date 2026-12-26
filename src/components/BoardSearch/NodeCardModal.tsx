import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useInputCapture } from "@/hooks/use-input-capture";
import type { AnswerActions } from "@/hooks/use-answer-drafts";
import type { MindmapNode } from "@/utils/tree-layout";
import NodeCard from "./NodeCard";
import styles from "./NodeCardModal.module.css";

interface Props {
  tree: MindmapNode;
  node: MindmapNode;
  answers: AnswerActions;
  /** An editor is open over the card: it has the keyboard until it closes. */
  editing: boolean;
  onStep: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  onClose: () => void;
}

/** `Alt+S` in the node search: the highlighted node as a live card, over the search. */
export default function NodeCardModal({ tree, node, answers, editing, onStep, onOpenEditor, onClose }: Props) {
  useInputCapture();
  const { t } = useTranslation("common");
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!editing) dialogRef.current?.focus();
  }, [editing]);

  function handleKeyDown(event: React.KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose();
      return;
    }
    // A bare `E`, on the physical key, and not one being typed into the card's answer field.
    const typing = event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement;
    const bare = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
    if (event.code !== "KeyE" || !bare || typing) return;
    event.preventDefault();
    onOpenEditor(node.id);
  }

  return (
    <div className={styles.overlay} data-card-overlay="" onClick={onClose}>
      <div
        ref={dialogRef}
        className={styles.modal}
        role="dialog"
        aria-label={t("nodeCardLabel", { title: node.title })}
        tabIndex={-1}
        onClick={(event) => event.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <NodeCard tree={tree} node={node} answers={answers} onStep={onStep} onOpenEditor={onOpenEditor} />
      </div>
    </div>
  );
}

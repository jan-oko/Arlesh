import { useEffect, useRef, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import NodeIcon from "@/components/NodeIcon/NodeIcon";
import { useInputCapture } from "@/hooks/use-input-capture";
import { isNodeBlocked, type MindmapNode } from "@/utils/tree-layout";
import type { ClipboardOperation } from "@/stores/use-clipboard-store";
import styles from "./ClipboardList.module.css";

/** The popover's width on a desktop; `ClipboardList.module.css` draws the same. */
export const CLIPBOARD_LIST_WIDTH = 252;

const ICON_R = 7;

interface Props {
  operation: ClipboardOperation;
  nodes: readonly MindmapNode[];
  heading: string;
  onGoTo: (id: string) => void;
  onCancel: () => void;
}

/** What the clipboard chip's popover holds: the cut or copied nodes by name, and the way to cancel. */
export default function ClipboardList({ operation, nodes, heading, onGoTo, onCancel }: Props) {
  const { t } = useTranslation("common");
  const ref = useRef<HTMLDivElement>(null);
  // The view's keys are off while it is open, so Escape closes it and leaves the cut alone.
  useInputCapture();

  // Focus moves in when it opens, and goes back where it was if closing left it nowhere.
  useEffect(() => {
    const before = document.activeElement;
    ref.current?.querySelector("button")?.focus();
    return () => {
      const lost = document.activeElement === null || document.activeElement === document.body;
      if (lost && before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, []);

  return (
    <div ref={ref} className={styles.panel} aria-label={t(`clipboardChip.${operation}.list`)} role="group">
      <strong className={styles.heading}>{heading}</strong>
      <div className={styles.list}>
        {nodes.map((node) => {
          const tint: CSSProperties & Record<`--${string}`, string> = node.color === undefined ? {} : { "--clipboard-tint": node.color };
          return (
            <button key={node.id} type="button" role="menuitem" className={styles.node} style={tint} onClick={() => onGoTo(node.id)}>
              <svg width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`} aria-hidden="true">
                <NodeIcon
                  kind={node.kind} status={node.status} verdict={node.verdict} expired={node.expired === true}
                  isBlocked={isNodeBlocked(node)} isHabit={node.flow?.isHabit === true} compound={node.compound === true}
                  cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color={node.color ?? "var(--text-secondary)"} opacity={1}
                />
              </svg>
              <span className={styles.title} dir="auto">{node.title}</span>
            </button>
          );
        })}
      </div>
      <div className={styles.foot}>
        <span>{t("clipboardChip.hint")}</span>
        <button type="button" role="menuitem" className={styles.cancel} onClick={onCancel}>{t(`clipboardChip.${operation}.cancel`)}</button>
      </div>
    </div>
  );
}

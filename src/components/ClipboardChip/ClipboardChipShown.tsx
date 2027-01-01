import { useCallback, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import ContextMenuShell from "@/components/ContextMenuShell/ContextMenuShell";
import { useCutNodes } from "@/hooks/use-cut-nodes";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { useTabStores } from "@/stores/tab-stores-context";
import CutList, { CUT_LIST_WIDTH } from "./CutList";
import ScissorsIcon from "./ScissorsIcon";
import styles from "./CutChip.module.css";

/** The × that cancels; its accessible name is the translated "Cancel the cut". */
const CANCEL_GLYPH = "×";
/** Room kept between the popover and the chip, and the window's edge. */
const GAP_PX = 8;

interface Props {
  compact: boolean;
}

/** The chip while a cut is pending: the count, which opens the list, and the ×. */
export default function CutChipShown({ compact }: Props) {
  const { t } = useTranslation("common");
  const nodes = useCutNodes();
  const setClipboard = useClipboardStore((s) => s.setClipboard);
  const { view, mindmap } = useTabStores();
  const openRef = useRef<HTMLButtonElement>(null);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const close = useCallback(() => setAt(null), []);

  if (nodes.length === 0) return null;

  const count = t("cutChip.count", { count: nodes.length });
  const cancel = () => setClipboard(null);

  function toggle() {
    const box = openRef.current?.getBoundingClientRect();
    if (at !== null || box === undefined) { close(); return; }
    const x = Math.max(GAP_PX, Math.min(box.right - CUT_LIST_WIDTH, window.innerWidth - CUT_LIST_WIDTH - GAP_PX));
    setAt({ x, y: box.bottom + GAP_PX });
  }

  /** On the Mindmap the canvas shows it; elsewhere it is entered, as the node search does. */
  function goTo(id: string) {
    close();
    if (view.getState().view === "mindmap") mindmap.getState().requestReveal(id);
    else mindmap.getState().enterSubtree(id);
  }

  return (
    <div className={compact ? `${styles.chip} ${styles.compact}` : styles.chip}>
      <button
        ref={openRef}
        type="button"
        className={styles.open}
        aria-label={count}
        title={count}
        aria-haspopup="menu"
        aria-expanded={at !== null}
        // A press on the chip is not a press outside its own popover: the click closes it.
        onMouseDown={(event) => event.stopPropagation()}
        onClick={toggle}
      >
        <ScissorsIcon />
        {!compact && <span className={styles.wide}>{count}</span>}
        <span className={compact ? undefined : styles.narrow}>{nodes.length}</span>
      </button>
      <button type="button" className={styles.cancel} aria-label={t("cutChip.cancel")} title={t("cutChip.cancel")} onClick={cancel}>
        {CANCEL_GLYPH}
      </button>
      {at !== null && createPortal(
        <ContextMenuShell x={at.x} y={at.y} onClose={close}>
          <CutList nodes={nodes} heading={count} onGoTo={goTo} onCancel={cancel} />
        </ContextMenuShell>,
        document.body,
      )}
    </div>
  );
}

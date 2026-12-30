import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import type { ArchiveOffer } from "@/utils/hand-archive";
import ContextMenuShell from "@/components/ContextMenuShell/ContextMenuShell";
import styles from "@/components/NodeContextMenu/NodeContextMenu.module.css";

interface Props {
  x: number;
  y: number;
  /** The hand archive's item: Archive, or Unarchive on the one archived; `null` on a row that takes none. */
  archive: ArchiveOffer;
  onArchive: () => void;
  /** Opens the row's editor (the row is already selected). */
  onEdit: () => void;
  /** Deletes the row as the Delete key does (the row is already selected). */
  onDelete: () => void;
  onClose: () => void;
}

/**
 * The List View's row context menu, on a right-click or a long-press. It holds Edit — on every row,
 * since full screen hides the action bar's —, the hand archive (Task 269): Archive, or Unarchive on
 * the row archived, and Delete, set apart at the end as in the Mindmap's menu. Every other row
 * gesture already has its key. Drawn in the Mindmap's menu style; `ContextMenuShell` closes it.
 */
export default function RowContextMenu({ x, y, archive, onArchive, onEdit, onDelete, onClose }: Props) {
  const { t } = useTranslation("contextMenu");

  return createPortal(
    <ContextMenuShell x={x} y={y} onClose={onClose}>
      <button type="button" role="menuitem" className={styles.item} onClick={() => { onEdit(); onClose(); }}>
        {t("edit")}
      </button>
      {archive !== null && (
        <button type="button" role="menuitem" className={styles.item} onClick={() => { onArchive(); onClose(); }}>
          {t(archive)}
        </button>
      )}
      <div className={styles.separator} role="separator" />
      <button type="button" role="menuitem" className={styles.item} onClick={() => { onDelete(); onClose(); }}>
        {t("delete")}
      </button>
    </ContextMenuShell>,
    document.body,
  );
}

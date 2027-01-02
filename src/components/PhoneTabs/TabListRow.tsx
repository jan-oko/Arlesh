import { useEffect, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import ActionIcon, { type ActionIconName } from "@/components/ActionIcon/ActionIcon";
import { useHoldAndLift } from "@/hooks/use-hold-and-lift";
import type { TabRowDrag } from "@/hooks/use-tab-drag";
import TabRenameField from "./TabRenameField";
import styles from "./PhoneTabs.module.css";

const CLOSE_GLYPH = "×";

interface Props {
  icon: ActionIconName;
  /** The tab's name, or else its root. */
  label: string;
  /** Root (for a named tab), view and preset. */
  detail: string;
  /** The name the user gave the tab; empty when it has none. */
  name: string;
  /** The derived label: what an empty name gives back. */
  root: string;
  current: boolean;
  /** A pinned tab wears a pin where the × would be. */
  pinned: boolean;
  /** The first row past the pinned ones, which stands a little apart from them. */
  afterPinned: boolean;
  editing: boolean;
  /** The drag handle; absent with a single tab. */
  grip?: ReactNode;
  /** While some row is being dragged: how this one is drawn. */
  drag?: TabRowDrag | undefined;
  onSwitch: () => void;
  /** Absent on the last tab, which cannot be closed from here, and on a pinned one. */
  onClose?: () => void;
  /** A held finger lifted. */
  onHold: () => void;
  onCommit: (name: string) => void;
  onCancel: () => void;
}

/** One tab in the tab list: a tap switches to it, a long-press opens its menu. */
export default function TabListRow(props: Props) {
  const { icon, label, detail, current, pinned, editing, onClose } = props;
  const { t } = useTranslation(["touch", "common"]);
  const ref = useRef<HTMLLIElement>(null);
  const press = useHoldAndLift({ onTap: props.onSwitch, onHoldLift: props.onHold });

  // The sheet opens with the current tab in view, however many there are. (Absent in jsdom.)
  useEffect(() => {
    if (current) ref.current?.scrollIntoView?.({ block: "nearest" });
    // Once, as the sheet opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const { drag } = props;
  const rowClass = [
    styles.row,
    current ? styles.rowCurrent : "",
    props.afterPinned ? styles.rowAfterPinned : "",
    drag === undefined ? "" : drag.lifted ? styles.rowLifted : styles.rowShifting,
  ].filter(Boolean).join(" ");

  if (editing) {
    return (
      <li ref={ref} className={rowClass}>
        <span className={styles.icon}><ActionIcon name={icon} /></span>
        <TabRenameField name={props.name} placeholder={props.root} onCommit={props.onCommit} onCancel={props.onCancel} />
      </li>
    );
  }

  return (
    <li ref={ref} className={rowClass} style={drag?.style}>
      {props.grip}
      <button type="button" className={styles.go} aria-current={current ? "true" : undefined} {...press}>
        <span className={styles.icon}><ActionIcon name={icon} /></span>
        <span className={styles.text}>
          <b className={styles.label} dir="auto">{label}</b>
          <small className={styles.detail} dir="auto">{detail}</small>
        </span>
      </button>
      {pinned && (
        <span className={styles.pin} role="img" aria-label={t("common:tabPinned")}>
          <ActionIcon name="pin" size={18} />
        </span>
      )}
      {onClose !== undefined && (
        <button type="button" className={styles.close} aria-label={t("touch:tabsClose", { name: label })} onClick={onClose}>
          {CLOSE_GLYPH}
        </button>
      )}
    </li>
  );
}

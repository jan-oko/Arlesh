import type { KeyboardEvent, PointerEvent } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import ActionIcon from "@/components/ActionIcon/ActionIcon";
import styles from "./PhoneTabs.module.css";

interface Props {
  /** The tab's label, for the button's accessible name. */
  label: string;
  onDragStart: (event: PointerEvent<HTMLElement>) => void;
  /** Moves the row one place: `-1` up, `1` down. */
  onStep: (delta: 1 | -1) => void;
  /** Another list's grip: its own name and look. */
  accessibleName?: string;
  className?: string | undefined;
  iconSize?: number;
}

/** A row's drag handle, of the phone's tab list and the saved list; the arrow keys move it too. */
export default function TabGrip({ label, onDragStart, onStep, accessibleName, className, iconSize = 20 }: Props) {
  const { t } = useTranslation("touch");

  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    event.stopPropagation();
    const grip = event.currentTarget;
    flushSync(() => onStep(event.key === "ArrowUp" ? -1 : 1));
    // Moving the row in the list takes the focus off it.
    grip.focus();
  }

  return (
    <button
      type="button"
      className={className ?? styles.grip}
      aria-label={accessibleName ?? t("tabsMove", { name: label })}
      onPointerDown={onDragStart}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => event.preventDefault()}
    >
      <ActionIcon name="grip" size={iconSize} />
    </button>
  );
}

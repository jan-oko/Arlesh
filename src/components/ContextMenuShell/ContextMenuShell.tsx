import { useEffect, useRef, type ReactNode, type SyntheticEvent } from "react";
import { useInputCapture } from "@/hooks/use-input-capture";
import { usePhoneLayout } from "@/hooks/use-media-query";
import styles from "@/components/NodeContextMenu/NodeContextMenu.module.css";

interface Props {
  x: number;
  y: number;
  onClose: () => void;
  children: ReactNode;
}

/** Keeps a sheet's event from the React tree it is drawn from: a portal's events bubble into it. */
function keep(event: SyntheticEvent): void {
  event.stopPropagation();
}

/** A long-press on the backdrop asks for no menu: neither the webview's nor one beneath. */
function refuseContextMenu(event: SyntheticEvent): void {
  event.preventDefault();
  event.stopPropagation();
}

/**
 * The phone layout's sheet around a context menu. It takes every tap outside the menu, so the tap
 * closes the menu and does nothing else. It reads as a dialog, which is how Android's back finds it
 * (`dismissTopSheet` sends it Escape), and holds the view's keys off while it is open.
 *
 * It closes on the **click**, the last event of a tap: gone any earlier, the rest of the tap would
 * land on what it covered. A mouse press would not do: a view's touch gestures cancel the emulated
 * mouse events of a tap on a node.
 */
function MenuSheet({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  useInputCapture();
  return (
    <div
      className={styles.backdrop}
      role="dialog"
      onClick={(event) => {
        event.stopPropagation();
        if (event.target === event.currentTarget) onClose();
      }}
      onDoubleClick={keep}
      onMouseDown={keep}
      onContextMenu={refuseContextMenu}
    >
      {children}
    </div>
  );
}

/**
 * The frame of a context menu and its ways out: Escape; on a desktop a mouse press outside it; in
 * the phone layout, where it is a bottom sheet, a tap on the backdrop or Android's back.
 */
export default function ContextMenuShell({ x, y, onClose, children }: Props) {
  const phone = usePhoneLayout();
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    function onMouseDown(event: MouseEvent) {
      if (ref.current !== null && event.target instanceof Node && !ref.current.contains(event.target)) onClose();
    }
    window.addEventListener("keydown", onKeyDown, true);
    // The sheet's backdrop is the way out there, and closes on the click (see `MenuSheet`).
    if (!phone) document.addEventListener("mousedown", onMouseDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      document.removeEventListener("mousedown", onMouseDown);
    };
  }, [onClose, phone]);

  const menu = (
    <div ref={ref} className={styles.menu} style={{ left: x, top: y }} role="menu">
      {children}
    </div>
  );
  return phone ? <MenuSheet onClose={onClose}>{menu}</MenuSheet> : menu;
}

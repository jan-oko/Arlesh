import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useFocusTrap } from "@/hooks/use-focus-trap";
import { useInputCapture } from "@/hooks/use-input-capture";
import type { SurfaceAnchor } from "@/stores/use-saved-tabs-ui-store";
import styles from "./SavedTabs.module.css";

const EDGE_PX = 8;

interface Props {
  label: string;
  at: SurfaceAnchor | null;
  children: ReactNode;
  /** Escape: one level back. */
  onBack: () => void;
  /** A second `Ctrl+B`. */
  onClose: () => void;
  /** A press outside. */
  onDismiss: () => void;
}

/**
 * The floating box the saved-tabs menu and forms are drawn in. It holds the keyboard, so the view's
 * keys are off behind it, and closes on Escape, a press outside and a second `Ctrl+B`.
 */
export default function SavedTabsPopover({ label, at, children, onBack, onClose, onDismiss }: Props) {
  useInputCapture();
  const trap = useFocusTrap<HTMLDivElement>();
  const handlers = useRef({ onBack, onClose, onDismiss });
  const [left, setLeft] = useState(at?.x);

  useEffect(() => { handlers.current = { onBack, onClose, onDismiss }; });

  // Kept on screen: the button sits wherever the tabs left it.
  useLayoutEffect(() => {
    const box = trap.current;
    if (at === null || box === null) return;
    setLeft(Math.max(EDGE_PX, Math.min(at.x, window.innerWidth - box.offsetWidth - EDGE_PX)));
  }, [at, trap]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const again = event.ctrlKey && !event.altKey && !event.shiftKey && event.code === "KeyB";
      if (event.key !== "Escape" && !again) return;
      event.preventDefault();
      event.stopPropagation();
      if (again) handlers.current.onClose();
      else handlers.current.onBack();
    }
    function onPress(event: MouseEvent) {
      const target = event.target instanceof Element ? event.target : null;
      // The bookmark button closes it itself; a notice's Undo is not a press outside.
      if (target === null || trap.current?.contains(target) || target.closest("[data-saved-tabs-button], [data-toast]")) return;
      handlers.current.onDismiss();
    }
    window.addEventListener("keydown", onKeyDown, true);
    document.addEventListener("mousedown", onPress);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      document.removeEventListener("mousedown", onPress);
    };
  }, [trap]);

  const style: CSSProperties = at === null ? {} : { left: left ?? at.x, top: at.y, transform: "none" };

  return (
    <div ref={trap} className={styles.popover} style={style} role="dialog" aria-label={label}>
      {children}
    </div>
  );
}

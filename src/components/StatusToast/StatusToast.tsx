import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { toastStack } from "@/utils/toast-stack";
import { dismissDelay, TOAST_FADE_MS } from "@/utils/toast-timing";
import styles from "./StatusToast.module.css";

interface Props {
  message: string;
  onDismiss: () => void;
  /** One thing to do about what is said, as a button. */
  action?: { label: string; run: () => void };
  /** Stays until its owner takes it down. */
  persistent?: boolean;
}

/** The shortest a toast with a button stays up, so there is time to reach it. */
const ACTION_MIN_MS = 6000;

/**
 * A transient notice about the thing the user just acted on — a refused typed-child chord, a
 * convert-to-flow error.
 *
 * It takes no position. It used to be placed at the anchor node's laid-out position, which is a
 * d3 *layout* coordinate (display root at the origin, half the tree negative) rendered outside the
 * canvas's pan/zoom transform, so the number never meant what the CSS read it as and long messages
 * ran off the left edge. Nothing near the node was worth that: the node the message is about is
 * the selected one, already on screen and already highlighted. See the stylesheet.
 */
export default function StatusToast({ message, onDismiss, action, persistent = false }: Props) {
  const delay = action === undefined ? dismissDelay(message) : Math.max(ACTION_MIN_MS, dismissDelay(message));
  // A toast with a button waits while the pointer or the focus is on it.
  const [held, setHeld] = useState(false);
  const stays = persistent || held;

  useEffect(() => {
    if (stays) return;
    const timer = setTimeout(onDismiss, delay);
    return () => clearTimeout(timer);
  }, [onDismiss, delay, stays]);

  // The one inline style, and deliberately not a coordinate: the fade has to start when this
  // particular message has been read, or a longer toast would sit invisible until it unmounted.
  // It overrides only the delay of the stylesheet's `animation` shorthand.
  const style = stays ? { animation: "none" } : { animationDelay: `${(delay - TOAST_FADE_MS) / 1000}s` };
  const holds = action === undefined
    ? {}
    : {
        onMouseEnter: () => setHeld(true),
        onMouseLeave: () => setHeld(false),
        onFocus: () => setHeld(true),
        onBlur: () => setHeld(false),
      };

  return createPortal(
    <div
      className={`${styles.toast}${action === undefined ? "" : ` ${styles.actionable}`}`}
      style={style}
      role={action === undefined ? undefined : "status"}
      data-toast=""
      {...holds}
    >
      {message}
      {action !== undefined && (
        <button type="button" className={styles.action} onClick={action.run}>{action.label}</button>
      )}
    </div>,
    toastStack(styles.stack ?? ""),
  );
}

/** How long an idle callback is waited for before it runs anyway. */
const IDLE_TIMEOUT_MS = 1000;

/**
 * Runs `task` after `delayMs`, once the browser is idle (at once after the delay where it cannot
 * say). Returns the cancel.
 */
export function whenIdle(task: () => void, delayMs: number): () => void {
  let idle: number | null = null;
  const timer = window.setTimeout(() => {
    if (typeof window.requestIdleCallback !== "function") task();
    else idle = window.requestIdleCallback(task, { timeout: IDLE_TIMEOUT_MS });
  }, delayMs);
  return () => {
    window.clearTimeout(timer);
    if (idle !== null) window.cancelIdleCallback(idle);
  };
}

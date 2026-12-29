/**
 * When the last key or pointer press was made, so the time from a press to its node on screen can
 * be logged: the number the user feels, waiting in the window's own queue included.
 */

/** A press older than this is not the one a node arrived for. */
const STALE_MS = 10_000;

let pressedAt: number | null = null;

// The window's own clock at the moment it hears the press. The event's `timeStamp` would also count
// a wait in the window's queue, but WebKitGTK does not keep it on this clock.
const note = (): void => {
  pressedAt = performance.now();
};

// Listened for from the moment the module loads, in the capture phase: the hotkeys, which listen
// later, stop the keys they take from reaching anything registered after them.
if (typeof window !== "undefined") {
  window.addEventListener("keydown", note, true);
  window.addEventListener("pointerdown", note, true);
}

/** How long ago the last press was made, when it was recent. */
export function sincePress(): number | undefined {
  if (pressedAt === null) return undefined;
  const elapsed = performance.now() - pressedAt;
  return elapsed >= 0 && elapsed < STALE_MS ? elapsed : undefined;
}

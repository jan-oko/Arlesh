import { useCallback, useId, useSyncExternalStore } from "react";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { useLiveEffect, usePanel } from "@/hooks/use-panel";

/**
 * Marks the calling component as capturing the keyboard, suppressing the view-level hotkeys.
 *
 * Modals call this with no argument: the mount itself is the signal, so there is no flag left
 * behind when the component stops rendering. Inline editors, which stay mounted around their input,
 * pass whether they are currently editing.
 */
export function useInputCapture(active = true): void {
  const token = useId();
  const acquire = useInputCaptureStore((s) => s.acquire);
  const release = useInputCaptureStore((s) => s.release);

  useLiveEffect(() => {
    if (!active) return;
    acquire(token);
    return () => release(token);
  }, [active, token, acquire, release]);
}

/**
 * Whether any modal or inline editor is currently on screen. A view beside the one in use reads
 * `false` whatever is open, so it does not render each time a modal does: its keys are off anyway.
 */
export function useIsInputCaptured(): boolean {
  const { inUse } = usePanel();
  const subscribe = useCallback((onChange: () => void) => {
    const stops = [useInputCaptureStore.subscribe(onChange), inUse.subscribe(onChange)];
    return () => stops.forEach((stop) => stop());
  }, [inUse]);
  return useSyncExternalStore(subscribe, () => inUse.getState().live && useInputCaptureStore.getState().captors.size > 0);
}

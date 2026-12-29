import { useContext, useEffect, useSyncExternalStore, type DependencyList } from "react";
import { PanelContext, type Panel } from "@/stores/panel-context";
import { useTabsStore } from "@/stores/use-tabs-store";

export function usePanel(): Panel {
  return useContext(PanelContext);
}

/** An effect that stands only while the calling view is the one in use. */
export function useLiveEffect(effect: () => void | (() => void), deps: DependencyList): void {
  const { inUse } = usePanel();
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    const enter = () => {
      const result = effect();
      cleanup = typeof result === "function" ? result : undefined;
    };
    const leave = () => {
      cleanup?.();
      cleanup = undefined;
    };
    if (inUse.getState().live) enter();
    const stop = inUse.subscribe((next, previous) => {
      if (next.live === previous.live) return;
      if (next.live) enter();
      else leave();
    });
    return () => {
      stop();
      leave();
    };
    // The caller's `deps` stand for `effect`, as `useEffect`'s do.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [inUse, ...deps]);
}

/** Whether the calling view is in use, for the little that draws differently: it renders on a change. */
export function usePanelLive(): boolean {
  const { inUse } = usePanel();
  return useSyncExternalStore(inUse.subscribe, () => inUse.getState().live);
}

/** The tab the calling view draws. */
export function usePanelTabId(): string {
  const { tabId } = usePanel();
  return useTabsStore((s) => tabId ?? s.activeTabId);
}

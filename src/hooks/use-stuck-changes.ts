import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { listenQuitAsked, listenStuckChanges, stuckChanges, takeRestartNote } from "@/api/stuck";
import { activeTabStores } from "@/hooks/use-system-back";
import { useStuckStore } from "@/stores/use-stuck-store";

function toast(message: string): void {
  activeTabStores()?.mindmap.getState().showToast({ nodeId: "", message });
}

/**
 * Keeps this window's copy of the stuck-change warning, answers the question a quit asks, and says
 * the two things that are only said once: that everything is saved after all, and what a restart
 * lost. Mounted once, at the app root.
 */
export function useStuckChanges(): void {
  const { t } = useTranslation("stuck");

  useEffect(() => {
    let subscribed = true;
    const stops: Array<() => void> = [];
    const keep = (stop: () => void) => {
      if (subscribed) stops.push(stop);
      else stop();
    };
    const { receive, ask } = useStuckStore.getState();
    void listenStuckChanges((report) => {
      receive(report);
      if (report.saved !== null) toast(t("saved", { count: report.saved }));
    }).then((stop) => {
      keep(stop);
      // Asked for once listening, so a window opened while a change is stuck shows it too.
      void stuckChanges().then((report) => {
        if (subscribed && report !== null) receive(report);
      });
    });
    void listenQuitAsked(() => ask("quit")).then(keep);
    return () => {
      subscribed = false;
      stops.forEach((stop) => stop());
    };
  }, [t]);

  useEffect(() => {
    void takeRestartNote().then((note) => {
      if (note === null) return;
      const parts = [t("restarted")];
      if (note.lost > 0) parts.push(t("notSaved", { count: note.lost }));
      if (note.maybe_saved > 0) parts.push(t("mayBeSaved", { count: note.maybe_saved }));
      toast(parts.join(" "));
    });
  }, [t]);
}

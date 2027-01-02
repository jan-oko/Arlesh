import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { StuckChange } from "@/api/stuck";
import type { MindmapLoad } from "@/api/mindmap";
import { useBoardStore } from "@/stores/use-board-store";
import { useStuckStore } from "@/stores/use-stuck-store";
import { changeLabel, type ChangeLabel } from "@/utils/change-names";
import { titleOnBoard } from "@/utils/board-title";

/** One change, as the strip and the dialog list it. */
export interface StuckLine {
  label: ChangeLabel;
  /** Whether this is the change Arlesh is stuck on. */
  isStuck: boolean;
  /** Where it stands: how long it has been stuck, waiting, or maybe saved already. */
  state: string;
}

/** How often the stuck change's time is redrawn. */
const REDRAW_MS = 1000;

function titleOf(change: StuckChange, load: MindmapLoad | null): string | null {
  if (change.title !== null) return change.title;
  return change.node === null || load === null ? null : titleOnBoard(load, change.node);
}

/** Every change that is not saved, in order, in plain words. Empty while there is no warning. */
export function useStuckList(): StuckLine[] {
  const { t } = useTranslation(["stuck", "undo"]);
  const changes = useStuckStore((s) => s.report?.changes);
  const receivedAt = useStuckStore((s) => s.receivedAt);
  const load = useBoardStore((s) => s.board?.load ?? null);
  const [now, setNow] = useState(() => Date.now());
  const isUp = (changes?.length ?? 0) > 0;

  useEffect(() => {
    if (!isUp) return;
    const timer = setInterval(() => setNow(Date.now()), REDRAW_MS);
    return () => clearInterval(timer);
  }, [isUp]);

  return useMemo(() => (changes ?? []).map((change) => {
    const states: string[] = [];
    if (change.maybe_saved) states.push(t("stuck:maybeSaved"));
    if (change.stuck_secs !== null) {
      const seconds = change.stuck_secs + Math.max(0, Math.round((now - receivedAt) / 1000));
      states.push(seconds < 60
        ? t("stuck:stuckForSeconds", { count: seconds })
        : t("stuck:stuckForMinutes", { count: Math.floor(seconds / 60) }));
    }
    return {
      label: changeLabel(t, change.name, change.count, titleOf(change, load)),
      isStuck: change.stuck_secs !== null,
      state: states.length > 0 ? states.join(" · ") : t("stuck:waiting"),
    };
  }), [changes, load, now, receivedAt, t]);
}

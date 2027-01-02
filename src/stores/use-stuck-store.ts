import { create } from "zustand";
import type { StuckReport } from "@/api/stuck";

/** Which way the app is being left, when the dialog asks about it. */
export type StuckAsk = "restart" | "quit";

interface StuckStore {
  /** What the backend last said, or `null` before it said anything. */
  report: StuckReport | null;
  /** When that arrived, which the stuck change's time is counted on from. */
  receivedAt: number;
  /** Whether the strip shows its list. */
  isListShown: boolean;
  /** The question the dialog is asking, if it is up. */
  asking: StuckAsk | null;
  /** Takes in a telling; an older one than what is held is ignored. */
  receive: (report: StuckReport) => void;
  toggleList: () => void;
  ask: (asking: StuckAsk | null) => void;
}

/** The warning about a stuck change. Not persisted: the backend holds it. */
export const useStuckStore = create<StuckStore>()((set) => ({
  report: null,
  receivedAt: 0,
  isListShown: false,
  asking: null,
  receive: (report) => set((state) => {
    if (state.report !== null && report.version < state.report.version) return state;
    const over = report.changes.length === 0;
    return {
      report,
      receivedAt: Date.now(),
      // The list and the dialog go with the warning.
      isListShown: !over && state.isListShown,
      asking: over ? null : state.asking,
    };
  }),
  toggleList: () => set((state) => ({ isListShown: !state.isListShown })),
  ask: (asking) => set({ asking }),
}));

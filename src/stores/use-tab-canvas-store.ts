import { create } from "zustand";

interface TabCanvasStore {
  /** Whether the phone's tab canvas is off its resting place: under a finger, or settling. */
  moving: boolean;
  setMoving: (moving: boolean) => void;
}

/** What the swipe on the bottom bars tells the canvas, which the panels read. */
export const useTabCanvasStore = create<TabCanvasStore>()((set) => ({
  moving: false,
  setMoving: (moving) => set({ moving }),
}));

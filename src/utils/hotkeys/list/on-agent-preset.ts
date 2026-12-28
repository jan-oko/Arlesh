import type { Binding } from "@/utils/hotkeys/chord";

/** What the On Agent preset binding acts on. */
export interface ListOnAgentPresetContext {
  /** Selects the List View's **On Agent** option, leaving the shared status preset untouched. */
  onSetOnAgentPreset: () => void;
}

/**
 * `Alt+G` — the List View's **On Agent** option, beside Review's `Alt+E`: the list's own preset,
 * cleared back to the shared one by a second press (the caller decides; see `ListView`).
 */
export const LIST_ON_AGENT_PRESET_BINDINGS: readonly Binding<ListOnAgentPresetContext>[] = [
  {
    id: "listView.preset.onAgent", section: "listView", chord: { code: "KeyG", alt: true },
    labelKey: "statusOnAgent", run: (c) => c.onSetOnAgentPreset(),
  },
];

import { afterEach, describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import "@/i18n";
import { useStuckChanges } from "./use-stuck-changes";
import { useStuckStore } from "@/stores/use-stuck-store";
import type { StuckReport } from "@/api/stuck";

const api = vi.hoisted(() => ({
  listenStuckChanges: vi.fn(),
  listenQuitAsked: vi.fn(),
  stuckChanges: vi.fn(),
  takeRestartNote: vi.fn(),
}));
const showToast = vi.hoisted(() => vi.fn());
vi.mock("@/api/stuck", () => api);
vi.mock("@/hooks/use-system-back", () => ({
  activeTabStores: () => ({ mindmap: { getState: () => ({ showToast }) } }),
}));

const stop = () => undefined;

function listen(): { tell: (report: StuckReport) => void; askQuit: () => void } {
  let tell: (report: StuckReport) => void = stop;
  let askQuit: () => void = stop;
  api.listenStuckChanges.mockImplementation((handler: typeof tell) => {
    tell = handler;
    return Promise.resolve(stop);
  });
  api.listenQuitAsked.mockImplementation((handler: typeof askQuit) => {
    askQuit = handler;
    return Promise.resolve(stop);
  });
  return { tell: (report) => tell(report), askQuit: () => askQuit() };
}

const STUCK: StuckReport = {
  version: 3,
  saved: null,
  changes: [{ name: "paste", count: 1, node: null, title: null, stuck_secs: 40, maybe_saved: false }],
};

describe("useStuckChanges", () => {
  afterEach(() => {
    vi.clearAllMocks();
    useStuckStore.setState({ report: null, receivedAt: 0, isListShown: false, asking: null });
  });

  it("shows a window opened while a change is stuck what is stuck", async () => {
    listen();
    api.stuckChanges.mockResolvedValue(STUCK);
    api.takeRestartNote.mockResolvedValue(null);

    renderHook(() => useStuckChanges());

    await waitFor(() => expect(useStuckStore.getState().report).toEqual(STUCK));
  });

  it("says the changes are saved once the warning ends that way", async () => {
    const { tell } = listen();
    api.stuckChanges.mockResolvedValue(null);
    api.takeRestartNote.mockResolvedValue(null);
    renderHook(() => useStuckChanges());

    tell({ version: 4, changes: [], saved: 1 });

    expect(showToast).toHaveBeenCalledWith({ nodeId: "", message: "Your change is saved" });
  });

  it("puts up the question a quit asks", () => {
    const { askQuit } = listen();
    api.stuckChanges.mockResolvedValue(null);
    api.takeRestartNote.mockResolvedValue(null);
    renderHook(() => useStuckChanges());

    askQuit();

    expect(useStuckStore.getState().asking).toBe("quit");
  });

  it("says after a restart what was lost", async () => {
    listen();
    api.stuckChanges.mockResolvedValue(null);
    api.takeRestartNote.mockResolvedValue({ lost: 3, maybe_saved: 1 });

    renderHook(() => useStuckChanges());

    await waitFor(() => expect(showToast).toHaveBeenCalledWith({
      nodeId: "",
      message: "Restarted. 3 changes were not saved. 1 change got no response from the server, so its state is unknown.",
    }));
  });
});

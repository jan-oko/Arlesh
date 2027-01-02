import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import "@/i18n";
import StuckStrip from "./StuckStrip";
import StuckDialog from "@/components/StuckDialog/StuckDialog";
import { useStuckStore } from "@/stores/use-stuck-store";
import type { StuckChange, StuckReport } from "@/api/stuck";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve(null)));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

function change(fields: Partial<StuckChange>): StuckChange {
  return { name: "paste", count: 1, node: null, title: null, stuck_secs: null, maybe_saved: false, ...fields };
}

const STUCK: StuckReport = {
  version: 1,
  saved: null,
  changes: [
    change({ stuck_secs: 15 }),
    change({ name: "update_task", title: "להזמין אוכל" }),
  ],
};

function receive(report: StuckReport): void {
  act(() => useStuckStore.getState().receive(report));
}

describe("the stuck-change warning", () => {
  beforeEach(() => {
    render(<><StuckStrip /><StuckDialog /></>);
  });

  afterEach(() => {
    vi.useRealTimers();
    invoke.mockClear();
    useStuckStore.setState({ report: null, receivedAt: 0, isListShown: false, asking: null });
  });

  it("shows nothing while nothing is stuck", () => {
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says how many changes are not saved and which one it is stuck on", () => {
    receive(STUCK);

    expect(screen.getByRole("alert")).toHaveTextContent("2 changes aren't saved yet. Arlesh is stuck on: Paste 1 node");
  });

  it("cannot be dismissed", () => {
    receive(STUCK);

    expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual(["Show", "Restart"]);
  });

  it("lists the stuck change with its time and what waits behind it, in order", () => {
    vi.useFakeTimers();
    receive(STUCK);
    fireEvent.click(screen.getByRole("button", { name: "Show" }));
    act(() => { vi.advanceTimersByTime(60_000); });

    const items = screen.getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("Paste 1 nodestuck for 1 min");
    expect(items[1]).toHaveTextContent("Edit a task: להזמין אוכלwaiting");
    expect(within(items[1] ?? document.body).getByText("להזמין אוכל")).toHaveAttribute("dir", "auto");
  });

  it("lists a change the server never answered as that, not as waiting", () => {
    receive({ ...STUCK, changes: [change({ stuck_secs: 20, maybe_saved: true })] });
    fireEvent.click(screen.getByRole("button", { name: "Show" }));

    expect(screen.getByRole("listitem")).toHaveTextContent("No response from server - unknown state · stuck for 20 s");
  });

  it("asks before restarting, with Keep waiting focused and Escape meaning it", () => {
    receive(STUCK);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));

    const dialog = screen.getByRole("alertdialog", { name: "Restart and lose these 2 changes?" });
    expect(within(dialog).getByRole("button", { name: "Keep waiting" })).toHaveFocus();
    fireEvent.keyDown(dialog, { key: "Escape" });

    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
  });

  it("restarts when told to", () => {
    receive(STUCK);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Restart" }));

    expect(invoke).toHaveBeenCalledWith("restart_losing_changes");
  });

  it("quits from the question a quit asked", () => {
    receive(STUCK);
    act(() => useStuckStore.getState().ask("quit"));
    fireEvent.click(screen.getByRole("button", { name: "Quit" }));

    expect(invoke).toHaveBeenCalledWith("quit_losing_changes");
  });

  it("copies the list", () => {
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    receive(STUCK);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy the list" }));

    expect(writeText).toHaveBeenCalledWith("Paste 1 node\nEdit a task: להזמין אוכל");
  });

  it("goes, with its dialog, when the change finishes", () => {
    receive(STUCK);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));

    receive({ version: 2, changes: [], saved: 2 });

    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });
});

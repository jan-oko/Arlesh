import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, within } from "@testing-library/react";
import SettingsModal from "./SettingsModal";
import { useViewStore } from "@/stores/use-view-store";
import { useDisplayStore } from "@/stores/use-display-store";
import { useThemeStore } from "@/stores/use-theme-store";
import { useCloseToTrayStore } from "@/stores/use-close-to-tray-store";
import { isAndroid } from "@/utils/platform";
import { useMcpRoots } from "@/hooks/use-mcp-roots";
import { undo } from "@/api/gesture";
import { useHelpStore } from "@/stores/use-help-store";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

vi.mock("@/hooks/use-mcp-roots");
vi.mock("@/api/app-version", () => ({ fetchAppVersion: () => new Promise(() => {}) }));
vi.mock("@/api/gesture", () => ({ gestureName: () => undefined, undo: vi.fn(() => Promise.resolve(null)), redo: vi.fn(() => Promise.resolve(null)), invoke: vi.fn() }));
vi.mock("@/utils/platform", () => ({ isAndroid: vi.fn(() => false) }));
// The endpoint section has its own test; here it only has to render quietly.
vi.mock("@/hooks/use-mcp-endpoint", () => ({
  useMcpEndpoint: () => ({ status: null, isBusy: false, error: null, restart: vi.fn(), setPort: vi.fn() }),
}));

beforeEach(() => {
  useViewStore.setState({ view: "mindmap", mindmapOrientation: "horizontal" });
  useDisplayStore.setState({
    asynchronousFirst: false, listBands: true, habitCollapseThreshold: 3,
    overdueFirst: true, listShowOverdueBorder: true,
    planCandidatesPathGrouping: false, planCandidatesParentOnly: false,
    planSplitBySubscope: false, planIncludePremorning: false,
  });
  useThemeStore.setState({ theme: "dark" });
  useCloseToTrayStore.setState({ closeToTray: true });
  vi.mocked(useMcpRoots).mockReturnValue({
    roots: [], candidates: [], isLoading: false, error: null,
    addRoot: vi.fn(), removeRoot: vi.fn(),
  });
});

function open(props: Partial<Parameters<typeof SettingsModal>[0]> = {}) {
  const onClose = vi.fn();
  const onOpenHotkeys = vi.fn();
  render(<SettingsModal onClose={onClose} onOpenHotkeys={onOpenHotkeys} {...props} />);
  return { onClose, onOpenHotkeys };
}

function goTo(page: string) {
  fireEvent.click(screen.getByRole("tab", { name: `page.${page}` }));
}

describe("SettingsModal", () => {
  it("lists every page, whichever view is active", () => {
    useViewStore.setState({ view: "list" });
    open();

    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
      "page.general", "page.mindmap", "page.list", "page.steps", "page.plan", "page.zen", "page.windows",
      "page.expectations", "page.mcp", "page.server", "page.devices",
      "page.notifications", "page.about",
    ]);
  });

  it("opens on General, with focus on its tab", () => {
    open();

    const general = screen.getByRole("tab", { name: "page.general" });
    expect(general).toHaveAttribute("aria-selected", "true");
    expect(general).toHaveFocus();
  });

  it("moves between pages with the arrow keys, wrapping at the ends", () => {
    open();
    const general = screen.getByRole("tab", { name: "page.general" });

    fireEvent.keyDown(general, { key: "ArrowDown" });
    expect(screen.getByRole("tab", { name: "page.mindmap" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tab", { name: "page.mindmap" })).toHaveFocus();

    fireEvent.keyDown(screen.getByRole("tab", { name: "page.mindmap" }), { key: "ArrowUp" });
    fireEvent.keyDown(screen.getByRole("tab", { name: "page.general" }), { key: "ArrowUp" });
    expect(screen.getByRole("tab", { name: "page.about" })).toHaveAttribute("aria-selected", "true");
  });

  it("reaches About, the last page, with End", () => {
    open();

    fireEvent.keyDown(screen.getByRole("tab", { name: "page.general" }), { key: "End" });

    expect(screen.getByRole("tab", { name: "page.about" })).toHaveFocus();
    expect(screen.getByRole("img", { name: "about.logoAlt" })).toBeInTheDocument();
  });

  it("closes on Escape", () => {
    const escaped = open();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(escaped.onClose).toHaveBeenCalledTimes(1);
  });

  it("leaves an Escape a nested dialog already handled alone", () => {
    const { onClose } = open();
    const handled = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    handled.preventDefault();

    screen.getByRole("dialog").dispatchEvent(handled);

    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes itself and opens the keyboard cheat-sheet from General", () => {
    const { onOpenHotkeys } = open();

    fireEvent.click(screen.getByRole("button", { name: "keyboardShortcuts" }));

    expect(onOpenHotkeys).toHaveBeenCalledTimes(1);
  });

  it("closes itself and opens Help from General", () => {
    useHelpStore.setState({ isOpen: false });
    const { onClose } = open();

    fireEvent.click(screen.getByRole("button", { name: "help" }));

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(useHelpStore.getState().isOpen).toBe(true);
  });

  it("toggles the theme on General", () => {
    open();

    fireEvent.click(screen.getByRole("checkbox", { name: "lightMode" }));

    expect(useThemeStore.getState().theme).toBe("light");
  });

  it("switches the Plan scope to matching by overlap on General, and back", () => {
    useDisplayStore.setState({ planScopeOverlapping: false });
    open();

    const control = screen.getByRole("checkbox", { name: "planScopeOverlapping" });
    fireEvent.click(control);
    expect(useDisplayStore.getState().planScopeOverlapping).toBe(true);
    fireEvent.click(control);
    expect(useDisplayStore.getState().planScopeOverlapping).toBe(false);
  });

  it("makes Start hide waits that have checks on General, off until switched on", () => {
    useDisplayStore.setState({ startHidesCheckedWaits: false });
    open();

    const control = screen.getByRole("checkbox", { name: "startHidesCheckedWaits" });
    expect(control).not.toBeChecked();
    fireEvent.click(control);
    expect(useDisplayStore.getState().startHidesCheckedWaits).toBe(true);
    fireEvent.click(control);
    expect(useDisplayStore.getState().startHidesCheckedWaits).toBe(false);
  });

  it("switches Started in Start and in Do separately on General: shown in Start, hidden in Do", () => {
    useDisplayStore.setState({ startShowsStarted: true, doShowsStarted: false });
    open();

    const start = screen.getByRole("checkbox", { name: "startShowsStarted" });
    const inDo = screen.getByRole("checkbox", { name: "doShowsStarted" });
    expect(start).toBeChecked();
    expect(inDo).not.toBeChecked();
    fireEvent.click(start);
    expect(useDisplayStore.getState().startShowsStarted).toBe(false);
    fireEvent.click(inDo);
    expect(useDisplayStore.getState().doShowsStarted).toBe(true);
  });

  it("turns close-to-tray off under Windows & tray", () => {
    open();
    goTo("windows");

    fireEvent.click(screen.getByRole("checkbox", { name: "closeToTray" }));

    expect(useCloseToTrayStore.getState().closeToTray).toBe(false);
  });

  it("flips the branch axis under Mindmap, where the Habit-history threshold no longer is", () => {
    open();
    goTo("mindmap");

    fireEvent.click(screen.getByRole("checkbox", { name: "verticalLayout" }));
    expect(useViewStore.getState().mindmapOrientation).toBe("vertical");
    expect(screen.queryByLabelText("collapse.thresholdLabel")).toBeNull();
  });

  it("stores the Habit-history threshold both views fold at under General", () => {
    open();

    const threshold = screen.getByLabelText("collapse.thresholdLabel");
    expect(threshold).toHaveValue(3);
    fireEvent.change(threshold, { target: { value: "7" } });
    fireEvent.blur(threshold);
    expect(useDisplayStore.getState().habitCollapseThreshold).toBe(7);
  });

  it("refuses a Habit-history threshold below two", () => {
    open();
    const threshold = screen.getByLabelText("collapse.thresholdLabel");

    fireEvent.change(threshold, { target: { value: "1" } });
    fireEvent.blur(threshold);

    expect(useDisplayStore.getState().habitCollapseThreshold).toBe(2);
  });

  it("switches Asynchronous first and the bands under List", () => {
    open();
    goTo("list");

    fireEvent.click(screen.getByRole("checkbox", { name: "asynchronousFirst" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "listBands" }));

    expect(useDisplayStore.getState().asynchronousFirst).toBe(true);
    expect(useDisplayStore.getState().listBands).toBe(false);
  });

  it("switches Overdue first and the overdue border under List, both on by default", () => {
    open();
    goTo("list");

    const overdueFirst = screen.getByRole("checkbox", { name: "overdueFirst" });
    const border = screen.getByRole("checkbox", { name: "listShowOverdueBorder" });
    expect(overdueFirst).toBeChecked();
    expect(border).toBeChecked();
    fireEvent.click(overdueFirst);
    fireEvent.click(border);

    expect(useDisplayStore.getState().overdueFirst).toBe(false);
    expect(useDisplayStore.getState().listShowOverdueBorder).toBe(false);
  });

  it("offers the card size under Steps", () => {
    open();
    goTo("steps");

    expect(screen.getByLabelText("zoomLabel")).toBeInTheDocument();
  });

  it("offers the phone's fill-the-screen switch under Steps, on by default", () => {
    useDisplayStore.setState({ stepsFillScreen: true });
    open();
    goTo("steps");

    const fill = screen.getByRole("checkbox", { name: "fillScreen" });
    expect(fill).toBeChecked();
    fireEvent.click(fill);
    expect(useDisplayStore.getState().stepsFillScreen).toBe(false);
  });

  it("offers the phone's planned-pane tabs switch under Plan, on by default, and stores the choice", () => {
    useDisplayStore.setState({ planPhoneTabs: true });
    open();
    goTo("plan");

    const tabs = screen.getByRole("checkbox", { name: "optionPhoneTabs" });
    expect(tabs).toBeChecked();
    fireEvent.click(tabs);
    expect(useDisplayStore.getState().planPhoneTabs).toBe(false);
    expect(JSON.parse(localStorage.getItem("arlesh-display") ?? "{}").state.planPhoneTabs).toBe(false);
  });

  it("offers the two system-bars choices on Android, with their defaults, and stores each", () => {
    vi.mocked(isAndroid).mockReturnValue(true);
    useDisplayStore.setState({ systemBars: "edgeToEdge", systemBarsFullscreen: "immersive" });
    open();

    const normal = screen.getByRole("radiogroup", { name: "systemBars" });
    const fullscreen = screen.getByRole("radiogroup", { name: "systemBarsFullscreen" });
    expect(within(normal).getAllByRole("radio")).toHaveLength(3);
    expect(within(normal).getByRole("radio", { name: "systemBarsMode.edgeToEdge" })).toBeChecked();
    expect(within(fullscreen).getByRole("radio", { name: "systemBarsMode.immersive" })).toBeChecked();
    fireEvent.click(within(fullscreen).getByRole("radio", { name: "systemBarsMode.standard" }));
    expect(within(fullscreen).getByRole("radio", { name: "systemBarsMode.standard" })).toBeChecked();
    expect(useDisplayStore.getState()).toMatchObject({ systemBars: "edgeToEdge", systemBarsFullscreen: "standard" });
    expect(JSON.parse(localStorage.getItem("arlesh-display") ?? "{}").state.systemBarsFullscreen).toBe("standard");
    vi.mocked(isAndroid).mockReturnValue(false);
  });

  it("hides the system-bars choices on the desktop", () => {
    open();
    expect(screen.queryByRole("radiogroup", { name: "systemBars" })).not.toBeInTheDocument();
  });

  it("offers the Zen View's badge switch under Zen, on by default", () => {
    useDisplayStore.setState({ zenShowBadges: true });
    open();
    goTo("zen");

    const badges = screen.getByRole("checkbox", { name: "showBadges" });
    expect(badges).toBeChecked();
    fireEvent.click(badges);
    expect(useDisplayStore.getState().zenShowBadges).toBe(false);
  });

  it("offers the Zen View's own Started switch under Zen, off by default", () => {
    useDisplayStore.setState({ zenShowsStarted: false });
    open();
    goTo("zen");

    const started = screen.getByRole("checkbox", { name: "showsStarted" });
    expect(started).not.toBeChecked();
    fireEvent.click(started);
    expect(useDisplayStore.getState().zenShowsStarted).toBe(true);
  });

  it("offers the Zen View's compound switch under Zen, on by default", () => {
    useDisplayStore.setState({ zenShowsCompound: true });
    open();
    goTo("zen");

    const compound = screen.getByRole("checkbox", { name: "showsCompound" });
    expect(compound).toBeChecked();
    fireEvent.click(compound);
    expect(useDisplayStore.getState().zenShowsCompound).toBe(false);
  });

  it("offers the Zen View's overdue-border switch under Zen, on by default", () => {
    useDisplayStore.setState({ zenShowOverdueBorder: true });
    open();
    goTo("zen");

    const border = screen.getByRole("checkbox", { name: "showOverdueBorder" });
    expect(border).toBeChecked();
    fireEvent.click(border);
    expect(useDisplayStore.getState().zenShowOverdueBorder).toBe(false);
  });

  it("holds both Plan panes' switches under Plan", () => {
    open();
    goTo("plan");

    fireEvent.click(screen.getByRole("checkbox", { name: "planView:optionParentOnly" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "planView:optionGroupByPath" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "planView:optionSubscopeSplit" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "planView:optionIncludePremorning" }));

    const display = useDisplayStore.getState();
    expect(display.planCandidatesParentOnly).toBe(true);
    expect(display.planCandidatesPathGrouping).toBe(true);
    expect(display.planSplitBySubscope).toBe(true);
    expect(display.planIncludePremorning).toBe(true);
  });

  it("offers the check-task prefix under Expectations", () => {
    open();
    goTo("expectations");

    expect(screen.getByLabelText("common:checkTaskPrefix")).toBeInTheDocument();
  });

  it("shows the MCP roots under Agents", () => {
    open();
    goTo("mcp");

    expect(screen.getByText("settings:mcp.none")).toBeInTheDocument();
  });

  it("undoes on Ctrl+Z while it is open, though it holds the keyboard", () => {
    open();

    fireEvent.keyDown(window, { code: "KeyZ", ctrlKey: true });

    expect(undo).toHaveBeenCalledTimes(1);
  });
});

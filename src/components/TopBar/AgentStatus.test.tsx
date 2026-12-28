import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, cleanup, render, screen, fireEvent } from "@testing-library/react";
import AgentStatus from "./AgentStatus";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { DEFAULT_TAB_STATE, readTabState } from "@/stores/tab-stores";
import { DEFAULT_LIST_FILTER } from "@/utils/list-filter";
import { useBoardStore } from "@/stores/use-board-store";
import { sendAnswerDrafts } from "@/api/answer-drafts";
import { storedRowId } from "@/test/stored-id";
import { fetchAgents } from "@/api/agents";
import type { AgentSummary } from "@/api/agents";
import { useAgentActivityStore } from "@/stores/use-agent-activity-store";
import { NO_AGENT_ACTIVITY } from "@/utils/agent-activity";
import type { AgentActivity } from "@/utils/agent-activity";
import { useDisplayStore } from "@/stores/use-display-store";
import { useSettingsStore } from "@/stores/use-settings-store";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: { count?: number }) =>
      options?.count === undefined ? key : `${key}:${options.count}`,
  }),
}));

vi.mock("@/api/agents", () => ({
  fetchAgents: vi.fn(),
  onAgentsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("@/api/board", () => ({
  onBoardItem: vi.fn(() => Promise.resolve(() => undefined)),
  onBoardPending: vi.fn(() => Promise.resolve(() => undefined)),
  boardPending: vi.fn(() => Promise.resolve(null)),
  onBoardChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));

vi.mock("@/api/answer-drafts", () => ({
  saveAnswerDraft: vi.fn(),
  clearAnswerDraft: vi.fn(),
  sendAnswerDrafts: vi.fn(),
}));
vi.mock("@/api/gesture", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/gesture")>()),
  withGesture: (_name: string, run: () => Promise<unknown>) => run(),
}));

type Cause = AgentSummary["at_capacity"];

function agent(id: number, cause: Cause): AgentSummary {
  return {
    agent: {
      id, name: `agent-${id}`, account: "work", session_uuid: "s", claim: null, locked: false,
      created_at: "2026-11-07T09:00:00", last_seen_at: null, parent_id: null,
    },
    standing: "unclaimed",
    at_capacity: cause,
  };
}

/** `held` agents at capacity (by hand, for the first), and the board's agent activity. */
function given(held: number, activity: Partial<AgentActivity> = {}): void {
  const agents = Array.from({ length: held }, (_, index) => agent(index + 1, { kind: "agent_locked" }));
  vi.mocked(fetchAgents).mockResolvedValue({ agents, accounts: [] });
  useAgentActivityStore.setState({ activity: { ...NO_AGENT_ACTIVITY, ...activity } });
}

/** Lets the overview read settle. */
async function flush(): Promise<void> {
  await act(async () => {
    await vi.waitFor(() => expect(fetchAgents).toHaveBeenCalled());
    await Promise.resolve();
    await Promise.resolve();
  });
}

function glyphs(): string[] {
  return Array.from(document.querySelectorAll("[data-glyph]")).map((svg) => svg.getAttribute("data-glyph") ?? "");
}

function activeTab() {
  const { tabs, activeTabId } = useTabsStore.getState();
  const tab = tabs.find((candidate) => candidate.id === activeTabId);
  if (tab === undefined) throw new Error("no active tab");
  return tab;
}

beforeEach(() => {
  localStorage.clear();
  reloadTabs();
  vi.clearAllMocks();
  useDisplayStore.setState({ showAgentStatus: true });
  useAgentActivityStore.setState({ stagedWaitIds: [] });
  useBoardStore.setState({ settle: () => Promise.resolve() });
  useSettingsStore.setState({ isOpen: false, page: "general", anchor: null });
});

describe("AgentStatus", () => {
  it("draws no head while nothing applies", async () => {
    given(0);
    render(<AgentStatus />);
    await flush();

    expect(screen.queryByRole("button")).toBeNull();
    expect(glyphs()).toEqual([]);
  });

  it.each([
    ["an agent at capacity", 1, {}, "capacity"],
    ["a task waiting for review", 0, { review: 1 }, "question"],
    ["another agent wait", 0, { waits: 1 }, "wait"],
    ["Agentic work On Agent", 0, { onAgent: 1 }, "on-agent"],
  ] as const)("with only %s, draws the head and that one icon", async (_name, held, activity, glyph) => {
    given(held, activity);
    render(<AgentStatus />);
    await flush();

    expect(glyphs()).toEqual(["head", glyph]);
  });

  it("orders the row capacity, review, waits, on agent, and spells out the counts", async () => {
    given(2, { review: 1, waits: 2, onAgent: 3 });
    render(<AgentStatus />);
    await flush();

    expect(glyphs()).toEqual(["head", "capacity", "question", "wait", "on-agent"]);
    expect(screen.getByRole("button").getAttribute("title")).toBe(
      "agentStatus.capacity:2 agentStatus.review:1 agentStatus.waits:2 agentStatus.onAgent:3 agentStatus.details",
    );
    expect(screen.getByRole("button", { name: /agentStatus\.review:1/ })).toBeDefined();
  });

  it("opens a menu whose Open line shows Settings on the Agents section", async () => {
    given(2, { waits: 1 });
    render(<AgentStatus />);
    await flush();

    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByRole("menu")).toBeDefined();
    fireEvent.click(screen.getByRole("menuitem", { name: "agentStatus.open: agentStatus.capacity:2" }));

    expect(useSettingsStore.getState()).toMatchObject({ isOpen: true, page: "mcp", anchor: "settings-agents" });
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("points the Open line at the one agent that is held back", async () => {
    given(1);
    render(<AgentStatus />);
    await flush();

    fireEvent.click(screen.getByRole("button"));
    fireEvent.click(screen.getByRole("menuitem", { name: "agentStatus.open: agentStatus.capacity:1" }));

    expect(useSettingsStore.getState().anchor).toBe("settings-agent-1");
  });

  it("shows the padlock for a derived lock too, not only one set by hand", async () => {
    vi.mocked(fetchAgents).mockResolvedValue({
      agents: [agent(1, { kind: "usage_limit", window: "five_hour", resets_at: "2999-01-01T00:00:00" })],
      accounts: [],
    });
    useAgentActivityStore.setState({ activity: NO_AGENT_ACTIVITY });
    render(<AgentStatus />);
    await flush();

    expect(glyphs()).toEqual(["head", "capacity"]);
  });

  describe.each([
    ["review", "review"],
    ["onAgent", "on_agent"],
    ["waits", "expectations"],
  ] as const)("the %s line's Show", (line, preset) => {
    async function show(): Promise<void> {
      given(0, { [line]: 1 });
      render(<AgentStatus />);
      await flush();
      fireEvent.click(screen.getByRole("button"));
      fireEvent.click(screen.getByRole("menuitem", { name: `agentStatus.show: agentStatus.${line}:1` }));
    }

    /** The tab the Show is pressed in: stepped into a subtree, with presets, a tag and a pill. */
    function narrowedTab() {
      const tab = activeTab();
      tab.stores.mindmap.getState().enterSubtree("project-3");
      tab.stores.filter.setState((s) => ({
        filter: {
          ...s.filter, statusMode: "start", privateMode: true, showOnAgent: false,
          tagFilters: [{ tagId: storedRowId(4), mode: "all" }],
        },
      }));
      tab.stores.listFilter.getState().setPreset("do");
      tab.stores.listFilter.getState().addPill("blocked", "not_blocked", "all");
      return tab;
    }

    it("opens a new tab at the board's root on its option, leaving this tab as it was", async () => {
      const original = narrowedTab();
      const before = readTabState(original.stores);

      await show();

      const opened = activeTab();
      expect(useTabsStore.getState().tabs.map((tab) => tab.id)).toEqual([original.id, opened.id]);
      expect(readTabState(original.stores)).toEqual(before);
      expect(readTabState(opened.stores)).toEqual({
        ...DEFAULT_TAB_STATE,
        view: { ...DEFAULT_TAB_STATE.view, view: "list" },
        listFilter: { ...DEFAULT_LIST_FILTER, preset },
      });
    });

    it("switches to the tab already on that option instead of opening another", async () => {
      await show();
      const opened = activeTab().id;
      useTabsStore.getState().openTab();
      const count = useTabsStore.getState().tabs.length;
      cleanup();

      await show();

      expect(useTabsStore.getState().tabs).toHaveLength(count);
      expect(activeTab().id).toBe(opened);
    });
  });

  it("closes the menu on Escape", async () => {
    given(1);
    render(<AgentStatus />);
    await flush();

    fireEvent.click(screen.getByRole("button"));
    fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("draws no head with its setting off, even with the lock on and waits pending", async () => {
    given(1, { review: 1, waits: 1, onAgent: 1 });
    useDisplayStore.setState({ showAgentStatus: false });
    render(<AgentStatus />);
    await flush();

    expect(screen.queryByRole("button")).toBeNull();
    expect(glyphs()).toEqual([]);
  });

  describe("staged answers", () => {
    const staged = [storedRowId(3), storedRowId(4)];
    const sendLine = () => screen.queryByRole("menuitem", { name: /agentStatus\.send: agentStatus\.staged/ });

    it("shows no staged icon and no Send line while nothing is staged", async () => {
      given(0, { review: 1 });
      render(<AgentStatus />);
      await flush();

      expect(glyphs()).toEqual(["head", "question"]);
      fireEvent.click(screen.getByRole("button"));
      expect(sendLine()).toBeNull();
    });

    it("shows the staged icon while something is staged, with the count in its tooltip", async () => {
      given(0, { review: 2, staged: 2 });
      useAgentActivityStore.setState({ stagedWaitIds: staged });
      render(<AgentStatus />);
      await flush();

      expect(glyphs()).toEqual(["head", "question", "staged"]);
      expect(screen.getByRole("button").getAttribute("title")).toContain("agentStatus.staged:2");
    });

    it("draws the head for staged answers alone", async () => {
      given(0);
      useAgentActivityStore.setState({ stagedWaitIds: staged });
      render(<AgentStatus />);
      await flush();

      expect(glyphs()).toEqual(["head", "staged"]);
    });

    it("has a Send line in the menu, with the count, that sends every staged wait the board shows", async () => {
      vi.mocked(sendAnswerDrafts).mockResolvedValue({ sent: [], skipped: [] });
      given(0, { review: 2, staged: 2 });
      useAgentActivityStore.setState({ stagedWaitIds: staged });
      render(<AgentStatus />);
      await flush();

      fireEvent.click(screen.getByRole("button"));
      expect(screen.getByText("agentStatus.staged:2")).toBeDefined();
      fireEvent.click(screen.getByRole("menuitem", { name: /agentStatus\.send: agentStatus\.staged/ }));

      await vi.waitFor(() => expect(sendAnswerDrafts).toHaveBeenCalledWith({ shown: staged }));
      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("draws nothing with the agent status turned off: the field and the palette are the ways to send", async () => {
      given(0, { review: 2, staged: 2 });
      useAgentActivityStore.setState({ stagedWaitIds: staged });
      useDisplayStore.setState({ showAgentStatus: false });
      render(<AgentStatus />);
      await flush();

      expect(screen.queryByRole("button")).toBeNull();
      expect(glyphs()).toEqual([]);
    });
  });
});

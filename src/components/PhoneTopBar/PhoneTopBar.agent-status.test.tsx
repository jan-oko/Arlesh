import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import PhoneTopBar from "./PhoneTopBar";
import { useAgentActivityStore } from "@/stores/use-agent-activity-store";
import { useDisplayStore } from "@/stores/use-display-store";
import { useFilterStore } from "@/stores/use-filter-store";
import { useListFilterStore } from "@/stores/use-list-filter-store";
import { useViewStore } from "@/stores/use-view-store";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { TOUCH_ONLY_QUERY } from "@/hooks/use-media-query";
import { NO_AGENT_ACTIVITY } from "@/utils/agent-activity";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));
vi.mock("@/components/FilterChips/FilterChips", () => ({ default: () => null }));
vi.mock("@/api/agents", () => ({
  fetchAgents: vi.fn(() => Promise.resolve({ agents: [], accounts: [] })),
  onAgentsChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));
vi.mock("@/api/board", () => ({
  onBoardItem: vi.fn(() => Promise.resolve(() => undefined)),
  onBoardPending: vi.fn(() => Promise.resolve(() => undefined)),
  boardPending: vi.fn(() => Promise.resolve(null)),
  onBoardChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));

beforeEach(() => {
  // Touch is the only pointer: the touch layout, which has no tab strip.
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === TOUCH_ONLY_QUERY,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
  localStorage.clear();
  reloadTabs();
  useDisplayStore.setState({ showAgentStatus: true });
});

afterEach(() => { vi.unstubAllGlobals(); });

describe("PhoneTopBar — the agent status's Show", () => {
  it.each([
    ["review", "review"],
    ["onAgent", "on_agent"],
    ["waits", "expectations"],
  ] as const)("turns the one view into the whole board's List View on the %s line's option", (line, preset) => {
    useAgentActivityStore.setState({ activity: { ...NO_AGENT_ACTIVITY, [line]: 1 }, stagedWaitIds: [] });
    useMindmapStore.getState().enterSubtree("project-3");
    useFilterStore.setState((s) => ({ filter: { ...s.filter, statusMode: "start" } }));
    useListFilterStore.getState().addPill("blocked", "not_blocked", "all");
    const shared = useFilterStore.getState().filter;
    const { pills } = useListFilterStore.getState().filter;
    render(<PhoneTopBar />);

    fireEvent.click(screen.getByRole("button", { name: /agentStatus\./ }));
    fireEvent.click(screen.getByRole("menuitem", { name: /agentStatus\.show/ }));

    expect(useTabsStore.getState().tabs).toHaveLength(1);
    expect(useViewStore.getState().view).toBe("list");
    expect(useMindmapStore.getState().subtreeRootId).toBeNull();
    expect(useListFilterStore.getState().filter.preset).toBe(preset);
    expect(useListFilterStore.getState().filter.pills).toEqual(pills);
    expect(useFilterStore.getState().filter).toBe(shared);
  });
});

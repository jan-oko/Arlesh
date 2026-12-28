import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import PhoneTopBar from "./PhoneTopBar";
import { useAgentActivityStore } from "@/stores/use-agent-activity-store";
import { useDisplayStore } from "@/stores/use-display-store";
import { useFilterStore } from "@/stores/use-filter-store";
import { useListFilterStore } from "@/stores/use-list-filter-store";
import { useViewStore } from "@/stores/use-view-store";
import { ALL_FILTER, ALL_LIST_FILTER } from "@/test/all-filter";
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
  onBoardChanged: vi.fn(() => Promise.resolve(() => undefined)),
}));

beforeEach(() => {
  useFilterStore.setState({ filter: { ...ALL_FILTER, statusMode: "start" }, popoverOpen: false });
  useListFilterStore.setState({ filter: { ...ALL_LIST_FILTER, preset: "start" } });
  useViewStore.setState({ view: "mindmap" });
  useDisplayStore.setState({ showAgentStatus: true });
});

describe("PhoneTopBar — the agent status's Show", () => {
  it.each([
    ["review", "review"],
    ["onAgent", "on_agent"],
  ] as const)("opens the %s line's option in the List View, touching no shared filter", (line, preset) => {
    useAgentActivityStore.setState({ activity: { ...NO_AGENT_ACTIVITY, [line]: 1 }, stagedWaitIds: [] });
    const shared = useFilterStore.getState().filter;
    render(<PhoneTopBar />);

    fireEvent.click(screen.getByRole("button", { name: /agentStatus\./ }));
    fireEvent.click(screen.getByRole("menuitem", { name: /agentStatus\.show/ }));

    expect(useViewStore.getState().view).toBe("list");
    expect(useListFilterStore.getState().filter.preset).toBe(preset);
    expect(useFilterStore.getState().filter).toBe(shared);
  });
});

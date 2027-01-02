import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { MindmapLoad } from "@/api/mindmap";
import type { CreateSavedTabRequest, SavedTab, UpdateSavedTabRequest } from "@/api/saved-tabs";
import "@/i18n";
import { useBoardStore } from "@/stores/use-board-store";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { useSavedTabActions } from "./use-saved-tabs";
import { useSavedTabFollow } from "./use-saved-tab-follow";
import { currentScopeKey } from "@/utils/current-scope";

const api = vi.hoisted(() => ({
  createSavedTab: vi.fn(), updateSavedTab: vi.fn(), deleteSavedTab: vi.fn(), moveSavedTab: vi.fn(),
}));
vi.mock("@/api/saved-tabs", () => api);

function row(request: CreateSavedTabRequest | (UpdateSavedTabRequest & { id: string })): SavedTab {
  const { id, name, place, setup } = request;
  return { id, name, place, setup, position: 1, created_at: "2027-01-02T12:00:00" };
}

function board(rows: SavedTab[]): MindmapLoad {
  return {
    domains: [], goals: [], tasks: [], commitments: [], expectations: [], infos: [], flows: [], flow_goals: [],
    flow_tasks: [], flow_commitments: [], flow_expectations: [], flow_cycles: [], flow_dependencies: [],
    block_reasons: [], task_dependencies: [], flow_instance_nodes: [], lifecycles: [], habits: [], saved_tabs: rows,
  };
}

const hear = (rows: SavedTab[]) => act(() => useSavedTabsStore.getState().receive(board(rows)));
const activeTab = () => {
  const { tabs, activeTabId } = useTabsStore.getState();
  const tab = tabs.find((candidate) => candidate.id === activeTabId);
  if (tab === undefined) throw new Error("no active tab");
  return tab;
};
const notice = () => useSavedTabsUiStore.getState().notice;
const shownNames = () => useSavedTabsStore.getState().rows?.map((saved) => saved.name);

/** A promise the test answers when it likes. */
function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  let reject: (error: unknown) => void = () => {};
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

function setup() {
  const { result } = renderHook(() => { useSavedTabFollow(); return useSavedTabActions(); });
  return result.current;
}

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  reloadTabs();
  useSavedTabsStore.setState({ rows: null, load: null, writes: [] });
  useSavedTabsUiStore.setState({ surface: null, notice: null, goneId: null });
  // The board comes to hold each write, as its publication would.
  useBoardStore.setState({
    settle: () => {
      useSavedTabsStore.getState().receive(board([...(useSavedTabsStore.getState().rows ?? [])]));
      return Promise.resolve();
    },
  });
  api.createSavedTab.mockImplementation((request: CreateSavedTabRequest) => Promise.resolve(row(request)));
  api.updateSavedTab.mockImplementation((id: string, request: UpdateSavedTabRequest) =>
    Promise.resolve(row({ ...request, id })));
  api.deleteSavedTab.mockResolvedValue(undefined);
});

describe("saving", () => {
  it("shows nothing until the server answers, and says it is under way", async () => {
    const answer = deferred<SavedTab>();
    let sent: CreateSavedTabRequest | undefined;
    api.createSavedTab.mockImplementation((request: CreateSavedTabRequest) => { sent = request; return answer.promise; });
    const actions = setup();
    hear([]);
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = actions.save(activeTab().id, "Bugs", null); });

    expect(shownNames()).toEqual([]);
    expect(activeTab().saved).toBeNull();
    expect(activeTab().customTitle).toBeNull();
    expect(notice()?.message).toBe("Saving “Bugs”…");

    await act(async () => { if (sent !== undefined) answer.resolve(row(sent)); await saving; });

    expect(shownNames()).toEqual(["Bugs"]);
    expect(activeTab().saved?.base.name).toBe("Bugs");
    expect(activeTab().customTitle).toBe("Bugs");
    expect(notice()?.message).toBe("Saved “Bugs”");
  });

  it("leaves no link and no row when it is refused", async () => {
    api.createSavedTab.mockRejectedValue({ kind: "internal", message: "the server is out of reach" });
    const actions = setup();
    hear([]);
    await act(() => actions.save(activeTab().id, "Bugs", null));
    expect(shownNames()).toEqual([]);
    expect(activeTab().saved).toBeNull();
    expect(notice()?.message).toBe("Not saved: the server is out of reach");
  });

  it("tells a list not yet heard from an empty one, and opens the field only for an ordinary tab", () => {
    const actions = setup();
    expect(useSavedTabsStore.getState().rows).toBeNull();
    act(() => actions.saveOrUpdate(activeTab().id, null));
    expect(useSavedTabsUiStore.getState().surface?.kind).toBe("save");
  });
});

describe("a linked tab", () => {
  async function linked() {
    const actions = setup();
    hear([]);
    await act(() => actions.save(activeTab().id, "Bugs", null));
    const saved = useSavedTabsStore.getState().rows?.[0];
    if (saved === undefined) throw new Error("not saved");
    return { actions, saved, tabId: activeTab().id };
  }

  it("is gone to, and a second one is opened only when asked", async () => {
    const { actions, saved, tabId } = await linked();
    act(() => { useTabsStore.getState().openTab(); });
    act(() => actions.open(saved.id));
    expect(activeTab().id).toBe(tabId);
    act(() => actions.open(saved.id, true));
    expect(useTabsStore.getState().tabs).toHaveLength(3);
    expect(useTabsStore.getState().tabs.filter((tab) => tab.saved?.id === saved.id)).toHaveLength(2);
  });

  it("says it is up to date when there is nothing to save", async () => {
    const { actions, tabId } = await linked();
    await act(() => actions.update(tabId));
    expect(api.updateSavedTab).not.toHaveBeenCalled();
    expect(notice()?.message).toBe("“Bugs” is up to date");
  });

  it("keeps its changes when an Update is undone", async () => {
    const { actions, saved, tabId } = await linked();
    act(() => activeTab().stores.view.getState().setView("list"));
    await act(() => actions.update(tabId));
    expect(notice()?.message).toBe("Updated “Bugs”");
    await act(async () => { notice()?.action?.run(); });
    expect(api.updateSavedTab).toHaveBeenLastCalledWith(saved.id, expect.objectContaining({
      setup: saved.setup, expected: expect.objectContaining({ name: "Bugs" }),
    }));
    expect(activeTab().stores.view.getState().view).toBe("list");
    expect(activeTab().saved?.base.setup).toBe(saved.setup);
  });

  it("takes its base back when the undo is refused, and says why", async () => {
    const { actions, tabId } = await linked();
    act(() => activeTab().stores.view.getState().setView("list"));
    await act(() => actions.update(tabId));
    const written = useSavedTabsStore.getState().rows?.[0];
    if (written === undefined) throw new Error("no row");
    hear([written]);
    api.updateSavedTab.mockRejectedValue({
      kind: "invalid_request", message: "changed", details: { reason: "changed_since" },
    });
    await act(async () => { notice()?.action?.run(); });
    expect(notice()?.message).toBe("“Bugs” was changed on another device since. Nothing was undone.");
    expect(activeTab().saved?.base.setup).toBe(written.setup);
  });

  it("follows another device while it matches, and keeps its changes once it differs", async () => {
    const { saved } = await linked();
    const inList = { ...saved, setup: saved.setup.replace('"view":"mindmap"', '"view":"list"') };
    hear([inList]);
    expect(activeTab().stores.view.getState().view).toBe("list");
    act(() => activeTab().stores.view.getState().setView("zen"));
    hear([{ ...saved, name: "Defects" }]);
    expect(activeTab().stores.view.getState().view).toBe("zen");
    expect(activeTab().customTitle).toBe("Defects");
  });

  it("is linked again when a removal is undone, at the place in the list it had", async () => {
    const { actions, saved } = await linked();
    await act(() => actions.remove(saved.id));
    expect(shownNames()).toEqual([]);
    expect(activeTab().saved?.id).toBe(saved.id);
    await act(async () => { notice()?.action?.run(); });
    expect(api.createSavedTab).toHaveBeenLastCalledWith(expect.objectContaining({ id: saved.id, position: 1 }));
    expect(shownNames()).toEqual(["Bugs"]);
  });

  it("keeps an answered write laid over a board that does not hold it yet", async () => {
    useBoardStore.setState({ settle: () => new Promise(() => {}) });
    const actions = setup();
    hear([]);
    await act(() => actions.save(activeTab().id, "Bugs", null));
    hear([]);
    expect(shownNames()).toEqual(["Bugs"]);
  });

  it("follows the current week again when the week is picked again, and keeps its link after a restart", async () => {
    const actions = setup();
    hear([]);
    const week = currentScopeKey("week", new Date());
    act(() => activeTab().stores.filter.getState().setPlanScope(week));
    await act(() => actions.save(activeTab().id, "Week", "current"));
    expect(activeTab().stores.filter.getState().filter.planScopeFollows).toBe("week");

    act(() => activeTab().stores.filter.getState().setPlanScope(null));
    expect(activeTab().stores.filter.getState().filter.planScopeFollows).toBeUndefined();
    act(() => activeTab().stores.filter.getState().setPlanScope(week));
    expect(activeTab().stores.filter.getState().filter.planScopeFollows).toBe("week");

    const link = activeTab().saved;
    act(() => reloadTabs());
    expect(activeTab().saved).toEqual(link);
  });

  it("stores a fixed week when that is what the field was answered with", async () => {
    const actions = setup();
    hear([]);
    act(() => activeTab().stores.filter.getState().setPlanScope(currentScopeKey("week", new Date())));
    await act(() => actions.save(activeTab().id, "Week", "fixed"));
    expect(activeTab().stores.filter.getState().filter.planScopeFollows).toBeUndefined();
    expect(activeTab().saved?.base.setup).not.toContain('"current"');
  });

  it("asks before opening one whose place was deleted", async () => {
    const { actions, saved } = await linked();
    hear([{ ...saved, place: { kind: "task", id: "gone" } }]);
    act(() => actions.open(saved.id, true));
    expect(useSavedTabsUiStore.getState().goneId).toBe(saved.id);
  });
});

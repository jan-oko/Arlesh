import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { getErrorMessage, isWireError } from "@/api/errors";
import { createSavedTab, deleteSavedTab, moveSavedTab, updateSavedTab, type SavedTab } from "@/api/saved-tabs";
import { savedTabPlaces } from "@/hooks/use-saved-tab-places";
import { useBoardStore } from "@/stores/use-board-store";
import { isWaiting, useSavedTabsStore, type SavedAnswer, type SavedWriteKind } from "@/stores/use-saved-tabs-store";
import { useSavedTabsUiStore, type SurfaceAnchor } from "@/stores/use-saved-tabs-ui-store";
import { readTabState, writeTabState } from "@/stores/tab-stores";
import { newTabId, useTabsStore, type Tab } from "@/stores/use-tabs-store";
import { hasAnythingToSave, scopeChoiceFor, type SavedContent, type SavedScope } from "@/utils/saved-tab-setup";
import { neighbours } from "@/utils/neighbours";
import { contentOf, newContent, tabStateOf, updatedContent } from "@/utils/saved-tab-link";
import { sameScopeKey } from "@/utils/scope-key";
import { tabLabel } from "@/utils/tab-label";

/** What the save field was answered with: the current scope, or this one fixed. */
export type ScopeChoice = "current" | "fixed";

export interface SavedTabActions {
  /** `Ctrl+D`: the save field for an ordinary tab, an Update for a linked one. */
  saveOrUpdate: (tabId: string, at: SurfaceAnchor | null) => void;
  /** Saves the tab as a new Saved Tab, and links it. */
  save: (tabId: string, name: string, choice: ScopeChoice | null) => Promise<void>;
  update: (tabId: string) => Promise<void>;
  /** Puts a linked tab back to what was saved. */
  back: (tabId: string) => void;
  rename: (rowId: string, name: string) => Promise<void>;
  remove: (rowId: string) => Promise<void>;
  /** Moves the row at `from` to the place `to` of the user's order. */
  move: (rowId: string, from: number, to: number) => Promise<void>;
  /** Goes to the tab linked to it in this window, or opens one; `fresh` always opens one. */
  open: (rowId: string, fresh?: boolean) => void;
}

function tabById(id: string): Tab | undefined {
  return useTabsStore.getState().tabs.find((tab) => tab.id === id);
}

function rowById(id: string): SavedTab | undefined {
  return useSavedTabsStore.getState().rows?.find((row) => row.id === id);
}

/** The scope the choice in the save field stores. */
function chosenScope(tab: Tab, choice: ScopeChoice | null, now: Date): SavedScope {
  const { planScope, planScopeFollows } = tab.stores.filter.getState().filter;
  if (choice !== "current") return planScope;
  if (planScopeFollows !== undefined) return { kind: "current", scope: planScopeFollows };
  return scopeChoiceFor(planScope, now) ?? planScope;
}

/** What a tab was when a write was sent, so that the answer does not undo what was done since. */
function pressed(tab: Tab) {
  return { tabId: tab.id, name: tab.customTitle, scope: tab.stores.filter.getState().filter.planScope };
}

/**
 * Links the tab to the row its save or update wrote, names it, and has it follow the current scope if
 * that is what was stored. Only what the tab has not changed since the press is touched.
 */
function linkAfterSave(at: ReturnType<typeof pressed>, row: SavedTab, now: Date): void {
  const tab = tabById(at.tabId);
  if (tab === undefined) return;
  const { setSaved, renameTab } = useTabsStore.getState();
  // The link first: a change of the tab's scope is read against it.
  setSaved(tab.id, { id: row.id, base: contentOf(row) });
  if (tab.customTitle === at.name) renameTab(tab.id, row.name);
  const { filter } = tab.stores.filter.getState();
  const sameScope = filter.planScope === at.scope
    || (filter.planScope !== null && at.scope !== null && sameScopeKey(filter.planScope, at.scope));
  if (!sameScope) return;
  const stored = tabStateOf(row, now).filter.planScopeFollows;
  const next = { ...filter };
  delete next.planScopeFollows;
  if (stored !== undefined) next.planScopeFollows = stored;
  if (next.planScopeFollows !== filter.planScopeFollows) tab.stores.filter.setState({ filter: next });
}

/**
 * The saved-tab actions of this window. Every write waits for the server: the list, the link and
 * the tab's name change only once it has answered, and the notice says a save is under way until
 * then.
 */
export function useSavedTabActions(): SavedTabActions {
  const { t } = useTranslation(["savedTabs", "common"]);

  return useMemo(() => {
    const ui = () => useSavedTabsUiStore.getState();
    const wholeTree = () => t("common:tabWholeTree");

    /** Sends one write, and resolves `null` if it was refused or one of this tab is already out. */
    async function write<T>(
      kind: SavedWriteKind, id: string, name: string,
      send: () => Promise<T>, answerOf: (value: T) => SavedAnswer,
      refused: (error: unknown) => string = (error) => t(
        kind === "delete" ? "savedTabs:removeFailed" : "savedTabs:failed", { message: getErrorMessage(error) },
      ),
    ): Promise<T | null> {
      const store = useSavedTabsStore.getState();
      if (isWaiting(store.writes, id)) return null;
      const key = store.begin(kind, id, name);
      const notice = ui().say({
        message: t(kind === "delete" ? "savedTabs:removing" : "savedTabs:saving", { name }), waiting: true,
      });
      try {
        const value = await send();
        useSavedTabsStore.getState().answer(key, answerOf(value));
        ui().dismiss(notice);
        // The answer stays laid over the list until the board itself holds it.
        void useBoardStore.getState().settle().finally(() => useSavedTabsStore.getState().finish(key));
        return value;
      } catch (error: unknown) {
        useSavedTabsStore.getState().finish(key);
        console.error("[arlesh] a saved-tab write failed:", error);
        ui().say({ message: refused(error) });
        return null;
      }
    }

    const answeredRow = (row: SavedTab): SavedAnswer => ({ row });

    async function undoUpdate(tabId: string, written: SavedTab, previous: SavedContent): Promise<void> {
      const linked = () => tabById(tabId)?.saved?.id === written.id;
      // Before the write is sent: the tab keeps its changes, as one that differs from what it heard.
      if (linked()) useTabsStore.getState().setSaved(tabId, { id: written.id, base: previous });
      const row = await write(
        "update", written.id, previous.name,
        () => updateSavedTab(written.id, { ...previous, expected: contentOf(written) }), answeredRow,
        (error) => {
          const details = isWireError(error) ? error.details : undefined;
          const changed = typeof details === "object" && details !== null
            && Reflect.get(details, "reason") === "changed_since";
          return changed
            ? t("savedTabs:undoRefused", { name: written.name })
            : t("savedTabs:failed", { message: getErrorMessage(error) });
        },
      );
      const current = rowById(written.id);
      if (row === null && linked() && current !== undefined) {
        useTabsStore.getState().setSaved(tabId, { id: written.id, base: contentOf(current) });
      }
    }

    async function restore(row: SavedTab): Promise<void> {
      await write(
        "create", row.id, row.name,
        () => createSavedTab({ id: row.id, ...contentOf(row), position: row.position }), answeredRow,
      );
    }

    async function save(tabId: string, name: string, choice: ScopeChoice | null): Promise<void> {
      const tab = tabById(tabId);
      if (tab === undefined) return;
      const now = new Date();
      const id = newTabId();
      const state = readTabState(tab.stores);
      const label = name.trim() === "" ? tabLabel(tab, wholeTree()) : name.trim();
      const content = newContent(state, label, chosenScope(tab, choice, now));
      const at = pressed(tab);
      const row = await write("create", id, label, () => createSavedTab({ id, ...content }), answeredRow);
      if (row === null) return;
      linkAfterSave(at, row, now);
      ui().say({ message: t("savedTabs:saved", { name: row.name }) });
    }

    async function update(tabId: string): Promise<void> {
      const tab = tabById(tabId);
      const row = tab?.saved == null ? undefined : rowById(tab.saved.id);
      if (tab === undefined || row === undefined) return;
      const now = new Date();
      const state = readTabState(tab.stores);
      if (!hasAnythingToSave({ customTitle: tab.customTitle, state }, row)) {
        ui().say({ message: t("savedTabs:upToDate", { name: row.name }) });
        return;
      }
      const previous = contentOf(row);
      const content = updatedContent(state, tabLabel(tab, wholeTree()), row, now);
      const at = pressed(tab);
      const written = await write("update", row.id, content.name, () => updateSavedTab(row.id, content), answeredRow);
      if (written === null) return;
      linkAfterSave(at, written, now);
      ui().say({
        message: t("savedTabs:updated", { name: written.name }),
        action: { label: t("savedTabs:undo"), run: () => void undoUpdate(tabId, written, previous) },
      });
    }

    function back(tabId: string): void {
      const tab = tabById(tabId);
      if (tab?.saved == null) return;
      const content = rowById(tab.saved.id) ?? tab.saved.base;
      if (savedTabPlaces(useSavedTabsStore.getState().load).isGone(content.place)) {
        ui().close(false);
        ui().showGone(tab.saved.id);
        return;
      }
      const { setSaved, renameTab } = useTabsStore.getState();
      setSaved(tabId, { id: tab.saved.id, base: contentOf(content) });
      renameTab(tabId, content.name);
      writeTabState(tab.stores, tabStateOf(content, new Date()));
    }

    async function rename(rowId: string, name: string): Promise<void> {
      const row = rowById(rowId);
      const trimmed = name.trim();
      if (row === undefined || trimmed === "" || trimmed === row.name) return;
      await write(
        "update", rowId, trimmed, () => updateSavedTab(rowId, { ...contentOf(row), name: trimmed }), answeredRow,
      );
    }

    async function remove(rowId: string): Promise<void> {
      const row = rowById(rowId);
      if (row === undefined) return;
      const removed = await write(
        "delete", rowId, row.name, async () => { await deleteSavedTab(rowId); return true; }, () => ({ deleted: true }),
      );
      if (removed === null) return;
      ui().say({
        message: t("savedTabs:removed", { name: row.name }),
        action: { label: t("savedTabs:undo"), run: () => void restore(row) },
      });
    }

    async function move(rowId: string, from: number, to: number): Promise<void> {
      const rows = useSavedTabsStore.getState().rows ?? [];
      const row = rows[from];
      if (row?.id !== rowId || to === from || to < 0 || to >= rows.length) return;
      const between = neighbours(rows.map((each) => each.id), from, to);
      await write(
        "move", rowId, row.name, async () => { await moveSavedTab(rowId, between); return true; },
        () => ({ moved: true }),
      );
    }

    function open(rowId: string, fresh = false): void {
      const row = rowById(rowId);
      if (row === undefined) return;
      if (savedTabPlaces(useSavedTabsStore.getState().load).isGone(row.place)) {
        ui().close(false);
        ui().showGone(rowId);
        return;
      }
      ui().close(false);
      const { tabs, activateTab, openTab } = useTabsStore.getState();
      const linked = fresh ? undefined : tabs.find((tab) => tab.saved?.id === rowId);
      if (linked !== undefined) {
        activateTab(linked.id);
        return;
      }
      openTab(tabStateOf(row, new Date()), { customTitle: row.name, saved: { id: rowId, base: contentOf(row) } });
    }

    function saveOrUpdate(tabId: string, at: SurfaceAnchor | null): void {
      const tab = tabById(tabId);
      if (tab === undefined) return;
      const { rows } = useSavedTabsStore.getState();
      // A link whose row is gone from the list reads as an ordinary tab.
      if (tab.saved !== null && rows === null) {
        ui().say({ message: t("savedTabs:loading") });
        return;
      }
      if (tab.saved !== null && rowById(tab.saved.id) !== undefined) {
        void update(tabId);
        return;
      }
      ui().show({ kind: "save", tabId, at, fromMenu: false });
    }

    return { saveOrUpdate, save, update, back, rename, remove, move, open };
  }, [t]);
}

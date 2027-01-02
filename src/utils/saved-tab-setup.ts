// Everything that reads a Saved Tab's setup (ADR 0023): reading it, writing it, comparing a tab
// with it, its scope and its place. Pure: no store, and no clock (`now` is a parameter).

import type { ScopeKey } from "@/api/scopes";
import type { TabState } from "@/stores/tab-stores";
import type { ViewState } from "@/stores/use-view-store";
import { parseTabState } from "@/stores/tab-persistence";
import type { FilterState } from "@/utils/filter-tree";
import { habitGroupFlowId } from "@/utils/habit-collapse";
import { PILL_DIMENSIONS, type ListFilterState } from "@/utils/list-filter";
import { localNowIso } from "@/utils/local-now";
import { currentDateIso } from "@/utils/scope-calendar";
import { keyContaining, sameScopeKey, scopeKeyFrom } from "@/utils/scope-key";
import type { CanonicalKind } from "@/utils/scope-ref";

/** A saved scope filter that opens on whatever day, week, month or season is current then. */
export interface CurrentScope {
  kind: "current";
  scope: CanonicalKind;
}

/** A setup's Plan scope: a fixed key, the current one, or none. */
export type SavedScope = ScopeKey | CurrentScope | null;

/** A setup's Mindmap filter: a tab's, with the scope as it is saved. */
export type SavedFilter = Omit<FilterState, "planScope" | "planScopeFollows"> & { planScope: SavedScope };

/** A Saved Tab's setup as this build reads it. */
export interface SavedSetup {
  view: ViewState;
  filter: SavedFilter;
  listFilter: ListFilterState;
  expandedHabitGroupIds: string[];
}

/** The node a Saved Tab is rooted at; `null` is the whole board. */
export interface SavedPlace {
  kind: string;
  id: string;
}

/** A Saved Tab's content. `setup` is the stored text, which may hold more than this build reads. */
export interface SavedContent {
  name: string;
  place: SavedPlace | null;
  setup: string;
}

/** What of a tab is compared with a Saved Tab. */
export interface SetupTab {
  customTitle: string | null;
  state: TabState;
}

const CURRENT_KINDS: readonly CanonicalKind[] = ["day", "week", "month", "season"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseObject(raw: string): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(raw);
    return isRecord(value) ? value : {};
  } catch {
    return {};
  }
}

function readScope(value: unknown): SavedScope {
  if (!isRecord(value) || value["kind"] !== "current") return scopeKeyFrom(value);
  const scope = CURRENT_KINDS.find((kind) => kind === value["scope"]);
  return scope === undefined ? null : { kind: "current", scope };
}

/** A stored setup, read as a restored tab is: what is missing or unknown reads as its default. */
export function readSetup(raw: string): SavedSetup {
  const source = parseObject(raw);
  const { view, filter, listFilter, expandedHabitGroupIds } = parseTabState(source);
  const storedFilter = source["filter"];
  const planScope = readScope(isRecord(storedFilter) ? storedFilter["planScope"] : null);
  return { view, filter: { ...filter, planScope }, listFilter, expandedHabitGroupIds };
}

/** The scope a tab stands on, as it would be saved if nothing were chosen. */
function tabScope({ planScope, planScopeFollows }: FilterState): SavedScope {
  return planScopeFollows === undefined ? planScope : { kind: "current", scope: planScopeFollows };
}

/** A tab's state as a setup, read through the same reader a stored setup goes through. */
function setupOf(state: TabState, planScope: SavedScope): SavedSetup {
  const { view, filter, listFilter, expandedHabitGroupIds } = parseTabState(state);
  return { view, filter: { ...filter, planScope }, listFilter, expandedHabitGroupIds };
}

/** The filter fields a Saved Tab holds: all of them but the app-wide settings the views add. */
type SavedFilterField = Exclude<
  keyof SavedFilter,
  "scopeMatch" | "startHidesCheckedWaits" | "startShowsStarted" | "doShowsStarted"
>;

/** Each saved filter field, an optional pill that is absent reading as off. */
function savedFilterFields(filter: SavedFilter): Record<SavedFilterField, unknown> {
  return {
    statusMode: filter.statusMode,
    modeIncludeFlows: filter.modeIncludeFlows,
    tagFilters: filter.tagFilters,
    showInfo: filter.showInfo,
    showFlow: filter.showFlow,
    privateMode: filter.privateMode,
    archivedMode: filter.archivedMode,
    backlogMode: filter.backlogMode,
    delegatedMode: filter.delegatedMode ?? "inactive",
    planScope: filter.planScope,
    showOnAgent: filter.showOnAgent ?? false,
    showReview: filter.showReview ?? false,
  };
}

/** A value with every list in one order and every object's keys in one: lists here are sets. */
function ordered(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical).sort();
  if (!isRecord(value)) return value;
  return Object.fromEntries(Object.keys(value).sort().map((key) => [key, ordered(value[key])]));
}

function canonical(value: unknown): string {
  return JSON.stringify(ordered(value));
}

/** What of a setup is compared: everything but the opened Habit histories. */
function comparable({ view, filter, listFilter }: SavedSetup): string {
  return canonical({ view, filter: savedFilterFields(filter), listFilter });
}

/** Whether a tab differs from a Saved Tab's content: what puts the dot on a linked tab. */
export function differs(tab: SetupTab, content: SavedContent): boolean {
  if (tab.customTitle !== content.name) return true;
  if (tab.state.subtreeRootId !== nodeKeyOf(content.place)) return true;
  return comparable(setupOf(tab.state, tabScope(tab.state.filter))) !== comparable(readSetup(content.setup));
}

/** Whether Update has anything to save: a difference, or other opened Habit histories. */
export function hasAnythingToSave(tab: SetupTab, content: SavedContent): boolean {
  if (differs(tab, content)) return true;
  return canonical(tab.state.expandedHabitGroupIds) !== canonical(readSetup(content.setup).expandedHabitGroupIds);
}

/** `stored` with each field replaced that does not already read as `next`'s. */
function keepStored(stored: unknown, read: object, next: object): Record<string, unknown> {
  const kept: Record<string, unknown> = isRecord(stored) ? { ...stored } : {};
  const readAs = new Map<string, unknown>(Object.entries(read));
  for (const [key, value] of Object.entries(next)) {
    if (canonical(readAs.get(key)) !== canonical(value)) kept[key] = value;
  }
  return kept;
}

function keepStoredList(stored: unknown, read: ListFilterState, next: ListFilterState): Record<string, unknown> {
  const { pills: readPills, ...readFlat } = read;
  const { pills: nextPills, ...nextFlat } = next;
  const kept = keepStored(stored, readFlat, nextFlat);
  const changed = PILL_DIMENSIONS.some((d) => canonical(readPills[d]) !== canonical(nextPills[d]));
  if (changed) kept["pills"] = keepStored(kept["pills"], readPills, nextPills);
  return kept;
}

/**
 * The text to store for a tab, with `planScope` as its scope. Written over `stored`, what this
 * build cannot read there is kept: a field that already reads as the tab's value stays as it was
 * stored, and fields, pill dimensions and keys it does not know are copied unchanged.
 */
export function writeSetup(stored: string | null, tab: TabState, planScope: SavedScope): string {
  const next = setupOf(tab, planScope);
  const filter = savedFilterFields(next.filter);
  if (stored === null) return JSON.stringify({ ...next, filter });
  const source = parseObject(stored);
  const read = readSetup(stored);
  const sameHistories = canonical(read.expandedHabitGroupIds) === canonical(next.expandedHabitGroupIds);
  return JSON.stringify({
    ...source,
    view: keepStored(source["view"], read.view, next.view),
    filter: keepStored(source["filter"], savedFilterFields(read.filter), filter),
    listFilter: keepStoredList(source["listFilter"], read.listFilter, next.listFilter),
    ...(sameHistories ? {} : { expandedHabitGroupIds: next.expandedHabitGroupIds }),
  });
}

/** The day that holds `now`, by the 02:00 boundary on the local clock. */
function today(now: Date): string {
  return currentDateIso(new Date(`${localNowIso(now)}Z`));
}

/** The concrete key a saved scope opens on. */
export function resolveScope(saved: SavedScope, now: Date): ScopeKey | null {
  if (saved === null || saved.kind !== "current") return saved;
  return keyContaining(saved.scope, today(now));
}

/**
 * "The current one" as a choice for `key`, when it is the current day, week, month or season;
 * `null` for any other scope, which can only be saved as it is.
 */
export function scopeChoiceFor(key: ScopeKey | null, now: Date): CurrentScope | null {
  if (key === null || key.kind === "part_of_day" || key.kind === "exact") return null;
  return sameScopeKey(key, keyContaining(key.kind, today(now))) ? { kind: "current", scope: key.kind } : null;
}

/**
 * The scope an Update stores over `stored`: a scope saved as fixed stays fixed while the tab is
 * still on it, and otherwise a current one becomes "the current one", as on a first save.
 */
export function scopeOnUpdate(stored: string, filter: FilterState, now: Date): SavedScope {
  const scope = tabScope(filter);
  if (scope === null || scope.kind === "current") return scope;
  const saved = readSetup(stored).filter.planScope;
  if (saved !== null && saved.kind !== "current" && sameScopeKey(saved, scope)) return saved;
  return scopeChoiceFor(scope, now) ?? scope;
}

/**
 * The place a node key names, split at its first `-`. A key with no dash names nothing on the
 * board, and reads as the whole board.
 */
export function placeOf(nodeKey: string | null): SavedPlace | null {
  const dash = nodeKey?.indexOf("-") ?? -1;
  if (nodeKey === null || dash === -1) return null;
  return { kind: nodeKey.slice(0, dash), id: nodeKey.slice(dash + 1) };
}

/** The node key of a place: the inverse of {@link placeOf}. */
export function nodeKeyOf(place: SavedPlace | null): string | null {
  return place === null ? null : `${place.kind}-${place.id}`;
}

/**
 * Whether a place was deleted, judged against the keys of every node on a whole, loaded board. A
 * folded run of Habit history is not a node there: it is live while its Habit is.
 */
export function isGone(place: SavedPlace | null, boardKeys: ReadonlySet<string>): boolean {
  const key = nodeKeyOf(place);
  if (key === null) return false;
  const habit = habitGroupFlowId(key);
  return !boardKeys.has(habit === undefined ? key : `flow-${habit}`);
}

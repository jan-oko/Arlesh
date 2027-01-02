// "The current" day, week, month or season, and the tabs that follow it (ADR 0023, decision 5).
// Pure: `now` is always a parameter.

import type { ScopeKey } from "@/api/scopes";
import type { FilterState } from "@/utils/filter-tree";
import { localNowIso } from "@/utils/local-now";
import { currentDateIso } from "@/utils/scope-calendar";
import { keyContaining, sameScopeKey } from "@/utils/scope-key";
import type { CanonicalKind } from "@/utils/scope-ref";

const FOLLOWABLE_KINDS: readonly CanonicalKind[] = ["day", "week", "month", "season"];

/** The hour, on the local clock, at which one day gives way to the next. */
const DAY_TURN_HOUR = 2;

/** A stored value as a kind that can be followed, or `undefined` if it is not one. */
export function followableKind(value: unknown): CanonicalKind | undefined {
  return FOLLOWABLE_KINDS.find((kind) => kind === value);
}

/** The key of the scope of `kind` that holds `now`, the day turning at 02:00 on the local clock. */
export function currentScopeKey(kind: CanonicalKind, now: Date): ScopeKey {
  return keyContaining(kind, currentDateIso(new Date(`${localNowIso(now)}Z`)));
}

/** `filter` on the scope it follows as of `now`; the same object when there is nothing to move. */
export function followCurrent(filter: FilterState, now: Date): FilterState {
  if (filter.planScopeFollows === undefined) return filter;
  const planScope = currentScopeKey(filter.planScopeFollows, now);
  if (filter.planScope !== null && sameScopeKey(filter.planScope, planScope)) return filter;
  return { ...filter, planScope };
}

/** Milliseconds from `now` to the next turn of the day, which is when any current scope changes. */
export function msToDayTurn(now: Date): number {
  const turn = new Date(now);
  turn.setHours(DAY_TURN_HOUR, 0, 0, 0);
  if (turn.getTime() <= now.getTime()) turn.setDate(turn.getDate() + 1);
  return turn.getTime() - now.getTime();
}

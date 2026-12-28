import { DEFAULT_FILTER, type FilterState } from "@/utils/filter-tree";
import { DEFAULT_LIST_FILTER, type ListFilterState } from "@/utils/list-filter";

/** A filter that hides nothing by status, for tests that are not about the default preset (Plan). */
export const ALL_FILTER: FilterState = { ...DEFAULT_FILTER, statusMode: "all" };

/** The List View's counterpart of {@link ALL_FILTER}. */
export const ALL_LIST_FILTER: ListFilterState = { ...DEFAULT_LIST_FILTER, preset: "all" };

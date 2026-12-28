import { storedRowId } from "@/test/stored-id";
import { describe, it, expect } from "vitest";
import {
  collapsedWithFoldedGroups,
  foldHabitRuns,
  habitRunId,
  isHabitGroupNode,
  levelsForRun,
  unitKey,
  type HabitCollapseLabels,
} from "@/utils/habit-collapse";
import type { CanonicalKind } from "@/utils/scope-ref";
import type { HabitIterationMeta, MindmapNode } from "@/utils/tree-layout";

/** Plain, un-localized stand-ins, so what a node reads is visible in the assertion. */
const LABELS: HabitCollapseLabels = {
  run: (habit, tally) => `${habit}: ${tally.passed} passed · ${tally.done} done, ${tally.missed} missed`,
  level: (unit, tally) => `${unit} · ${tally.done} done, ${tally.missed} missed`,
  unit: (level, anchorDate) => `${level}:${anchorDate}`,
  span: (start, end) => `${start}..${end}`,
};

const FLOW = storedRowId(7);

/** One day-long iteration anchored on `date`, whose window closed at 02:00 the next morning. */
function dayIteration(
  date: string,
  options: {
    done?: boolean; passed?: boolean; owed?: boolean; flowId?: string; flowTitle?: string; index?: number;
  } = {},
): MindmapNode {
  const next = new Date(`${date}T00:00:00Z`);
  next.setUTCDate(next.getUTCDate() + 1);
  const meta: HabitIterationMeta = {
    flowId: options.flowId ?? FLOW,
    flowTitle: options.flowTitle ?? "Journal",
    index: options.index ?? 0,
    scopeKind: "day",
    anchorDate: date,
    windowEnd: `${next.toISOString().slice(0, 10)}T02:00:00`,
    passed: options.passed ?? true,
    done: options.done ?? false,
    ...(options.owed === true ? { owed: true } : {}),
  };
  return {
    id: `habit-${meta.flowId}-${date}-virtual`,
    kind: "task",
    title: date,
    virtual: true,
    habitIteration: meta,
    position: meta.index,
    tagIds: [],
    children: [],
  };
}

/** One iteration of a coarser kind, anchored on the first day of its window. */
function iterationOfKind(kind: CanonicalKind, date: string, windowEnd: string, index: number): MindmapNode {
  const node = dayIteration(date, { index });
  return {
    ...node,
    id: `habit-${FLOW}-${kind}-${date}-virtual`,
    habitIteration: { ...node.habitIteration!, scopeKind: kind, windowEnd },
  };
}

function host(children: MindmapNode[]): MindmapNode {
  return { id: "goal-5", kind: "goal", title: "Fitness", position: 0, tagIds: [], children };
}

function titles(nodes: readonly MindmapNode[]): string[] {
  return nodes.map((node) => node.title);
}

describe("unitKey", () => {
  it("puts both halves of a Winter that straddles New Year in the same season and year", () => {
    expect(unitKey("season", "2026-12-20")).toBe(unitKey("season", "2027-01-10"));
    expect(unitKey("year", "2026-12-20")).toBe("2026");
    expect(unitKey("year", "2027-01-10")).toBe("2026");
  });

  it("keys a month by its calendar month and a week by its Sunday", () => {
    expect(unitKey("month", "2026-09-14")).toBe("2026-09");
    expect(unitKey("week", "2026-09-14")).toBe("2026-09-13");
  });
});

describe("levelsForRun", () => {
  function metas(nodes: readonly MindmapNode[]): HabitIterationMeta[] {
    return nodes.map((node) => node.habitIteration!);
  }

  it("inserts no week level for five days inside one week", () => {
    const run = ["2026-09-14", "2026-09-15", "2026-09-16", "2026-09-17", "2026-09-18"].map((d) => dayIteration(d));
    expect(levelsForRun(metas(run))).toEqual([]);
  });

  it("inserts a week level but no month level for three weeks inside one month", () => {
    const run = ["2026-09-07", "2026-09-14", "2026-09-21"].map((d) => dayIteration(d));
    expect(levelsForRun(metas(run))).toEqual(["week"]);
  });

  it("orders the levels coarsest first when a run spans months and weeks", () => {
    const run = ["2026-08-10", "2026-09-10", "2026-10-10"].map((d) => dayIteration(d));
    expect(levelsForRun(metas(run))).toEqual(["season", "month", "week"]);
  });

  it("never inserts a level at or below the iterations' own scope kind", () => {
    // Two months inside one Autumn: nothing coarser is spanned twice, and no month or week level
    // may be inserted under monthly iterations.
    const run = [
      iterationOfKind("month", "2026-09-01", "2026-10-01T02:00:00", 0),
      iterationOfKind("month", "2026-10-01", "2026-11-01T02:00:00", 1),
    ];
    expect(levelsForRun(metas(run))).toEqual([]);
  });

  it("groups seasons under a year only once the run spans more than one of them", () => {
    const oneYear = [
      iterationOfKind("season", "2026-03-01", "2026-06-01T02:00:00", 0),
      iterationOfKind("season", "2026-06-01", "2026-09-01T02:00:00", 1),
    ];
    expect(levelsForRun(metas(oneYear))).toEqual([]);

    const twoYears = [
      iterationOfKind("season", "2026-09-01", "2026-12-01T02:00:00", 0),
      iterationOfKind("season", "2027-03-01", "2027-06-01T02:00:00", 1),
    ];
    expect(levelsForRun(metas(twoYears))).toEqual(["year"]);
  });

  it("treats a sub-day Phase window as a day, so its iterations are the day nodes", () => {
    const run = ["2026-09-14", "2026-09-15"].map((d) => {
      const node = dayIteration(d);
      return { ...node, habitIteration: { ...node.habitIteration!, scopeKind: null } };
    });
    expect(levelsForRun(metas(run))).toEqual([]);
  });
});

describe("foldHabitRuns", () => {
  it("folds a run at the threshold and reads its tally", () => {
    const tree = host([
      dayIteration("2026-09-14", { done: true, index: 0 }),
      dayIteration("2026-09-15", { done: true, index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual(["Journal: 3 passed · 2 done, 1 missed"]);
  });

  it("leaves a run shorter than the threshold as its own iterations", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual(["2026-09-14", "2026-09-15"]);
  });

  it("always draws the iteration whose window is still open on its own", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
      dayIteration("2026-09-17", { index: 3, passed: false }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual(["Journal: 3 passed · 0 done, 3 missed", "2026-09-17"]);
  });

  it("keeps owed work out of the fold, drawn beside the run it sits in", () => {
    const tree = host([
      dayIteration("2026-09-14", { done: true, index: 0 }),
      dayIteration("2026-09-15", { owed: true, index: 1 }),
      dayIteration("2026-09-16", { done: true, index: 2 }),
      dayIteration("2026-09-17", { done: true, index: 3 }),
      dayIteration("2026-09-18", { index: 4, passed: false }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual([
      "Journal: 3 passed · 3 done, 0 missed",
      "2026-09-15",
      "2026-09-18",
    ]);
  });

  it("does not fold a run made short by the owed work taken out of it", () => {
    const tree = host([
      dayIteration("2026-09-14", { done: true, index: 0 }),
      dayIteration("2026-09-15", { owed: true, index: 1 }),
      dayIteration("2026-09-16", { done: true, index: 2 }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual(["2026-09-14", "2026-09-15", "2026-09-16"]);
  });

  it("folds each Habit's iterations only with its own", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
      dayIteration("2026-09-14", { index: 0, flowId: storedRowId(9) }),
      dayIteration("2026-09-15", { index: 1, flowId: storedRowId(9) }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual([
      "Journal: 3 passed · 0 done, 3 missed",
      "2026-09-14",
      "2026-09-15",
    ]);
  });

  it("leaves every other node where it was", () => {
    const tree = host([
      { id: "task-1", kind: "task", title: "Buy shoes", position: 0, tagIds: [], children: [] },
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
    ]);

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children)).toEqual(["Buy shoes", "Journal: 3 passed · 0 done, 3 missed"]);
  });

  it("folds runs wherever they sit in the tree, not only under the root", () => {
    const tree: MindmapNode = {
      id: "root", kind: "domain", title: "Root", position: 0, tagIds: [],
      children: [host([
        dayIteration("2026-09-14", { index: 0 }),
        dayIteration("2026-09-15", { index: 1 }),
        dayIteration("2026-09-16", { index: 2 }),
      ])],
    };

    const folded = foldHabitRuns(tree, 3, LABELS);

    expect(titles(folded.children[0]?.children ?? [])).toEqual(["Journal: 3 passed · 0 done, 3 missed"]);
  });

  it("gives the run node the span of its iterations' days for the tooltip", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
    ]);

    const run = foldHabitRuns(tree, 3, LABELS).children[0];

    expect(run?.habitGroup?.spanStart).toBe("2026-09-14");
    expect(run?.habitGroup?.spanEnd).toBe("2026-09-16");
    expect(run?.habitGroup?.spanLabel).toBe("2026-09-14..2026-09-16");
  });

  it("expands into week nodes, each carrying its own tally, when the run spans weeks", () => {
    const dates = ["2026-09-08", "2026-09-09", "2026-09-15", "2026-09-16"];
    const tree = host(dates.map((d, i) => dayIteration(d, { index: i, done: i === 0 })));

    const run = foldHabitRuns(tree, 3, LABELS).children[0];

    expect(titles(run?.children ?? [])).toEqual([
      "week:2026-09-08 · 1 done, 1 missed",
      "week:2026-09-15 · 0 done, 2 missed",
    ]);
    expect(titles(run?.children[0]?.children ?? [])).toEqual(["2026-09-08", "2026-09-09"]);
  });

  it("nests month over week when the run spans both", () => {
    // September and October both fall in Autumn, so no season level joins them.
    const dates = ["2026-09-10", "2026-09-20", "2026-10-10", "2026-10-20"];
    const tree = host(dates.map((d, i) => dayIteration(d, { index: i })));

    const run = foldHabitRuns(tree, 3, LABELS).children[0];

    expect(titles(run?.children ?? [])).toEqual([
      "month:2026-09-10 · 0 done, 2 missed",
      "month:2026-10-10 · 0 done, 2 missed",
    ]);
    expect(titles(run?.children[0]?.children ?? [])).toEqual([
      "week:2026-09-10 · 0 done, 1 missed",
      "week:2026-09-20 · 0 done, 1 missed",
    ]);
  });

  it("gives every group node a distinct id even where a week straddles two months", () => {
    const dates = ["2026-08-31", "2026-09-01", "2026-09-30", "2026-10-01"];
    const tree = host(dates.map((d, i) => dayIteration(d, { index: i })));

    const run = foldHabitRuns(tree, 3, LABELS).children[0];
    const ids: string[] = [];
    function visit(node: MindmapNode): void {
      ids.push(node.id);
      node.children.forEach(visit);
    }
    visit(run!);

    expect(new Set(ids).size).toBe(ids.length);
  });

  it("names the run node after its flow, so an expansion survives the run growing", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
    ]);

    const run = foldHabitRuns(tree, 3, LABELS).children[0];

    expect(run?.id).toBe(habitRunId(FLOW));
    expect(isHabitGroupNode(run!)).toBe(true);
  });

  it("names the Habit the run stands for, not only the tally", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0, flowTitle: "Stretch" }),
      dayIteration("2026-09-15", { index: 1, flowTitle: "Stretch" }),
      dayIteration("2026-09-16", { index: 2, flowTitle: "Stretch" }),
    ]);

    const run = foldHabitRuns(tree, 3, LABELS).children[0];

    expect(run?.title).toBe("Stretch: 3 passed · 0 done, 3 missed");
  });

  it("marks the run node virtual, so it can be neither edited nor dragged", () => {
    const tree = host([
      dayIteration("2026-09-14", { index: 0 }),
      dayIteration("2026-09-15", { index: 1 }),
      dayIteration("2026-09-16", { index: 2 }),
    ]);

    expect(foldHabitRuns(tree, 3, LABELS).children[0]?.virtual).toBe(true);
  });
});

// Every Habit numbers its iterations from 0 and a sibling's position is that number, so the loaded
// tree holds Habits under one parent interleaved: A0 B0 C0 A1 B1 C1 …
describe("foldHabitRuns with several Habits under one parent", () => {
  const DATES = ["2026-09-14", "2026-09-15", "2026-09-16", "2026-09-17"];

  interface HabitShape {
    title: string;
    flow: number;
    days: number;
    commitment?: boolean;
    open?: number;
    owed?: number;
  }

  function occurrence(habit: HabitShape, day: number): MindmapNode {
    const node = dayIteration(DATES[day]!, {
      flowId: storedRowId(habit.flow),
      flowTitle: habit.title,
      index: day,
      passed: day !== habit.open,
      owed: day === habit.owed,
    });
    return { ...node, title: `${habit.title}${day}`, kind: habit.commitment === true ? "commitment" : "task" };
  }

  /** The Habits' iterations as the loaded tree orders them: by position, one Habit after another. */
  function interleaved(...habits: HabitShape[]): MindmapNode[] {
    return DATES.flatMap((_, day) => habits.filter((habit) => day < habit.days).map((habit) => occurrence(habit, day)));
  }

  function summary(title: string, passed: number): string {
    return `${title}: ${passed} passed · 0 done, ${passed} missed`;
  }

  function folded(children: MindmapNode[]): string[] {
    return titles(foldHabitRuns(host(children), 3, LABELS).children);
  }

  it("folds two Habits to one node each", () => {
    const tree = interleaved({ title: "A", flow: 1, days: 3 }, { title: "B", flow: 2, days: 3 });
    expect(folded(tree)).toEqual([summary("A", 3), summary("B", 3)]);
  });

  it("folds three Habits, commitment and task ones alike", () => {
    const tree = interleaved(
      { title: "A", flow: 1, days: 3, commitment: true },
      { title: "B", flow: 2, days: 4 },
      { title: "C", flow: 3, days: 3, commitment: true },
    );
    expect(folded(tree)).toEqual([summary("A", 3), summary("B", 4), summary("C", 3)]);
  });

  it("keeps each Habit's open and owed iterations right after its own run", () => {
    const tree = interleaved(
      { title: "A", flow: 1, days: 4, owed: 1 },
      { title: "B", flow: 2, days: 4, open: 3 },
    );
    expect(folded(tree)).toEqual([summary("A", 3), "A1", summary("B", 3), "B3"]);
  });

  it("keeps a Habit under the threshold together beside one over it", () => {
    const tree = interleaved({ title: "A", flow: 1, days: 2 }, { title: "B", flow: 2, days: 3 });
    expect(folded(tree)).toEqual(["A0", "A1", summary("B", 3)]);
  });

  it("leaves the other children in their order and draws one run per Habit around them", () => {
    const note = (id: string): MindmapNode => ({ id, kind: "task", title: id, position: 1, tagIds: [], children: [] });
    const [a0, b0, a1, b1, a2, b2] = interleaved({ title: "A", flow: 1, days: 3 }, { title: "B", flow: 2, days: 3 });
    const tree = [note("before"), a0!, b0!, note("between"), a1!, b1!, a2!, b2!, note("after")];

    const run = foldHabitRuns(host(tree), 3, LABELS).children;

    expect(titles(run)).toEqual(["before", summary("A", 3), summary("B", 3), "between", "after"]);
    expect(run.map((node) => node.id)).toContain(habitRunId(storedRowId(1)));
    expect(new Set(run.map((node) => node.id)).size).toBe(run.length);
  });
});

describe("collapsedWithFoldedGroups", () => {
  const tree = host([
    dayIteration("2026-09-14", { index: 0 }),
    dayIteration("2026-09-15", { index: 1 }),
    dayIteration("2026-09-16", { index: 2 }),
  ]);
  const folded = foldHabitRuns(tree, 3, LABELS);

  it("collapses a run the user has not expanded", () => {
    const collapsed = collapsedWithFoldedGroups(folded, new Set(), new Set());
    expect(collapsed.has(habitRunId(FLOW))).toBe(true);
  });

  it("leaves an expanded run open", () => {
    const collapsed = collapsedWithFoldedGroups(folded, new Set(), new Set([habitRunId(FLOW)]));
    expect(collapsed.has(habitRunId(FLOW))).toBe(false);
  });

  it("keeps the nodes the user collapsed by hand", () => {
    const collapsed = collapsedWithFoldedGroups(folded, new Set(["goal-5"]), new Set());
    expect(collapsed.has("goal-5")).toBe(true);
  });

  // Opening a run is a request to see the shape of the history, not every day of it: the levels
  // it spans come up shut, exactly as the run itself does, and each opens on its own from there.
  describe("a run that spans two months", () => {
    const spanning = host(
      ["2026-09-10", "2026-09-20", "2026-10-10", "2026-10-20"].map((d, i) => dayIteration(d, { index: i })),
    );
    const run = foldHabitRuns(spanning, 3, LABELS).children[0];
    const months = run?.children ?? [];
    const september = months[0]?.id ?? "";
    const october = months[1]?.id ?? "";

    it("draws the scope levels of an opened run shut", () => {
      const collapsed = collapsedWithFoldedGroups(
        foldHabitRuns(spanning, 3, LABELS), new Set(), new Set([habitRunId(FLOW)]),
      );

      expect(collapsed.has(habitRunId(FLOW))).toBe(false);
      expect(collapsed.has(september)).toBe(true);
      expect(collapsed.has(october)).toBe(true);
    });

    it("opens one level without opening its neighbour", () => {
      const collapsed = collapsedWithFoldedGroups(
        foldHabitRuns(spanning, 3, LABELS), new Set(), new Set([habitRunId(FLOW), september]),
      );

      expect(collapsed.has(september)).toBe(false);
      expect(collapsed.has(october)).toBe(true);
    });

    it("keeps the week levels under an opened month shut in their turn", () => {
      const weeks = months[0]?.children ?? [];
      const collapsed = collapsedWithFoldedGroups(
        foldHabitRuns(spanning, 3, LABELS), new Set(), new Set([habitRunId(FLOW), september]),
      );

      expect(weeks).toHaveLength(2);
      for (const week of weeks) expect(collapsed.has(week.id)).toBe(true);
    });
  });
});

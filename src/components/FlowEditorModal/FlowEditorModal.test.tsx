import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import FlowEditorModal from "./FlowEditorModal";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { dir: () => "ltr" },
  }),
}));

// Coarse target filtering is covered by the hook's own tests; unrestricted (null) here.
vi.mock("@/hooks/use-valid-flow-targets", () => ({ useValidFlowTargets: () => null }));

// The recurrence load runs on mount for edit-mode flows; default to "not a habit".
vi.mock("@/api/flows", () => ({
  getFlowRecurrence: vi.fn().mockResolvedValue(null),
  habitCompletionCount: vi.fn().mockResolvedValue(0),
}));
vi.mock("@/api/scopes", () => ({
  getScope: vi.fn().mockResolvedValue({
    id: 1, kind: "week", label: "", start_date: "2026-01-04", end_date: "2026-01-10",
    week_id: null, month_id: null, season_id: null, day_id: null,
    part: null, start_datetime: null, end_datetime: null,
  }),
}));

import { getFlowRecurrence, habitCompletionCount, type FlowRecurrence } from "@/api/flows";
import { testKey } from "@/test/scope-key";
import { storedRowId } from "@/test/stored-id";

function mkFlow(overrides: Partial<MindmapNode> = {}): MindmapNode {
  return {
    id: `flow-${storedRowId(1)}`,
    rowId: storedRowId(1),
    kind: "flow",
    title: "Ship a feature",
    position: 0,
    tagIds: [],
    children: [],
    flow: { instanceType: "task", targetType: null, targetId: null, durationN: 2, durationKind: "week", windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false, rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null },
    ...overrides,
  };
}

function mkGoal(id: number, title: string): MindmapNode {
  return { id: `goal-${storedRowId(id)}`, rowId: storedRowId(id), kind: "goal", title, status: "active", position: 0, tagIds: [], children: [] };
}

const TARGETS = [mkGoal(7, "Backend Revamp"), mkGoal(8, "Frontend Polish")];

const defaultProps = {
  node: mkFlow(),
  availableTargets: TARGETS,
  allTags: [],
  domainNames: new Map<string, string>(),
  onSave: vi.fn().mockResolvedValue(undefined),
  onClose: vi.fn(),
};

beforeEach(() => { vi.clearAllMocks(); });

describe("FlowEditorModal — initial state", () => {
  it("pre-fills title, instance type, and flow scope from the node", () => {
    render(<FlowEditorModal {...defaultProps} />);
    expect(screen.getByDisplayValue("Ship a feature")).toBeInTheDocument();
    expect(screen.getByDisplayValue("2")).toBeInTheDocument();
    // Instance type "task" pill is active.
    expect(screen.getByRole("button", { name: "nodeKinds:task" })).toHaveClass(/statusPillActive/);
  });

  it("shows the existing target as a chip", () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow({ flow: { instanceType: "task", targetType: "goal", targetId: storedRowId(7), durationN: 1, durationKind: "week", windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false, rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null } })} />);
    expect(screen.getByText("Backend Revamp")).toBeInTheDocument();
  });
});

describe("FlowEditorModal — save", () => {
  it("saves the trimmed title, instance type, and flow scope", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith({
        title: "Ship a feature",
        instanceType: "task",
        targetType: null,
        targetId: null,
        durationN: 2,
        durationKind: "week",
        windowPart: null,
        windowTimeStart: null,
        windowTimeEnd: null,
        rootPlanKind: null,
        rootPlanStart: null,
        rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null,
        isPrivate: false,
        template: { asynchronous: false, compound: false, async_template: null },
        recurrence: null,
      }),
    );
  });

  it("saves the root's Compound flag and wait template on a task-instance flow", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "compoundOff" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "asynchronousOff" }));
    fireEvent.change(screen.getByLabelText("expectation:templateTitle"), { target: { value: "Reply" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({
        template: { asynchronous: true, compound: true, async_template: { title: "Reply", tag_ids: [] } },
      })),
    );
  });

  it("groups the repetition under its own subheading, apart from the root's own switches", () => {
    render(<FlowEditorModal {...defaultProps} />);
    expect(screen.getByRole("checkbox", { name: "compoundOff" })).toBeInTheDocument();
    const repetition = screen.getByRole("group", { name: "fieldRepetition" });
    expect(within(repetition).queryByRole("checkbox", { name: "compoundOff" })).toBeNull();
    expect(within(repetition).getByRole("checkbox", { name: "makeHabit" })).toBeInTheDocument();
  });

  it("offers neither on a goal-instance flow, and saves none", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("button", { name: "nodeKinds:goal" }));
    expect(screen.queryByRole("checkbox", { name: "compoundOff" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() => expect(defaultProps.onSave).toHaveBeenCalled());
    expect(defaultProps.onSave.mock.calls[0]?.[0]).not.toHaveProperty("template");
  });

  it("saves with goal instance type after clicking the goal pill", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("button", { name: "nodeKinds:goal" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ instanceType: "goal" })),
    );
  });

  it("selects a target from the search and saves its type and id", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.change(screen.getByPlaceholderText("placeholderTargetSearch"), { target: { value: "front" } });
    fireEvent.mouseDown(screen.getByText("Frontend Polish"));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ targetType: "goal", targetId: storedRowId(8) })),
    );
  });

  it("saves a null flow scope when instances are made unscoped", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    // Unticking the "scoped instances" checkbox clears the flow scope.
    fireEvent.click(screen.getByRole("checkbox", { name: "flowScoped" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ durationN: null, durationKind: null, windowPart: null, windowTimeStart: null, windowTimeEnd: null })),
    );
  });

  it("saves an exact Phase window with its time range", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.change(screen.getByLabelText("scopeDuration"), { target: { value: "exact" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ durationKind: "exact", durationN: 1, windowTimeStart: "10:00", windowTimeEnd: "12:00", windowPart: null }),
      ),
    );
  });

  it("saves a part-of-day Phase window with its band", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.change(screen.getByLabelText("scopeDuration"), { target: { value: "part" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ durationKind: "part", durationN: 1, windowPart: "evening", windowTimeStart: null }),
      ),
    );
  });

  it("saves a root Cycle Plan chosen for a task-instance span window", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    // Plan the root into day 3 of the 2-week window.
    fireEvent.change(screen.getByRole("combobox", { name: "cyclePlanKind" }), { target: { value: "day" } });
    fireEvent.click(screen.getByRole("button", { name: "kindDay 3" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rootPlanKind: "day", rootPlanStart: 3, rootPlanEnd: 3, verdictWindowN: null, verdictWindowKind: null }),
      ),
    );
  });

  it("plans the root into the whole flow window from the Plan dropdown's instance-scope option", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    const plan = screen.getByRole("combobox", { name: "cyclePlanKind" });
    // One section: the dropdown carries the whole-window option, and there is no separate pill.
    expect(screen.queryByRole("button", { name: "cyclePlanned" })).not.toBeInTheDocument();
    fireEvent.change(plan, { target: { value: "week" } });
    // The whole window has no cells to pick.
    expect(screen.queryByRole("button", { name: "kindWeek 1" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rootPlanKind: "week", rootPlanStart: 1, rootPlanEnd: 2 }),
      ),
    );
  });

  it("opens a root planned into the whole window on the instance-scope option, and No plan unplans it", async () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow({ flow: { ...mkFlow().flow!, rootPlanKind: "week", rootPlanStart: 1, rootPlanEnd: 2 } })} />);
    const plan = screen.getByRole("combobox", { name: "cyclePlanKind" });
    expect(plan).toHaveValue("week");
    fireEvent.change(plan, { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null }),
      ),
    );
  });

  it("omits the root plan for a goal-instance flow", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("button", { name: "nodeKinds:goal" }));
    // The plan kind select is not rendered for a goal instance.
    expect(screen.queryByRole("combobox", { name: "cyclePlanKind" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null }),
      ),
    );
  });

  it("saves a Recurrence when the habit toggle is enabled", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "makeHabit" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({
          recurrence: expect.objectContaining({ clock: "window", missPolicy: "archive", startDate: expect.any(String) }),
        }),
      ),
    );
  });

  it("saves an Unscoped Habit with an Interval clock and no miss policy", async () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "makeHabit" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "flowScoped" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({
          durationKind: null,
          recurrence: expect.objectContaining({ clock: "interval", missPolicy: null }),
        }),
      ),
    );
  });

  it("opens a new flow as a Habit with repeating already on, and saves the toggle's defaults", async () => {
    const blank = mkFlow({ id: "flow-new", title: "Journal" });
    delete blank.rowId;
    render(<FlowEditorModal {...defaultProps} node={blank} startAsHabit />);
    expect(screen.getByRole("checkbox", { name: "makeHabit" })).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({
          recurrence: {
            startDate: expect.any(String), gapN: null, gapKind: null, endDate: null,
            clock: "window", missPolicy: "archive", cooldownN: null, cooldownKind: null,
          },
        }),
      ),
    );
  });

  it("offers no Recurrence on a plain new flow — only Shift+H opens one as a Habit", () => {
    const blank = mkFlow({ id: "flow-new" });
    delete blank.rowId;
    render(<FlowEditorModal {...defaultProps} node={blank} />);
    expect(screen.queryByRole("checkbox", { name: "makeHabit" })).not.toBeInTheDocument();
  });

  it("prompts to reconcile when a schedule change collides with completed iterations", async () => {
    vi.mocked(getFlowRecurrence).mockResolvedValueOnce({
      flow_id: storedRowId(1), start_scope_id: testKey(1), gap_n: null, gap_kind: null, end_scope_id: null,
      clock: "window", miss_policy: "archive", cooldown_n: null, cooldown_kind: null,
    });
    vi.mocked(habitCompletionCount).mockResolvedValueOnce(2);
    render(<FlowEditorModal {...defaultProps} />);
    await waitFor(() => expect(habitCompletionCount).toHaveBeenCalled());

    // Change the flow window's N (2 → 3) — a schedule change.
    fireEvent.change(screen.getByLabelText("fieldFlowScope"), { target: { value: "3" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));

    // The reconcile prompt appears instead of saving directly.
    const forkBtn = await screen.findByRole("button", { name: "reconcileFork" });
    expect(defaultProps.onSave).not.toHaveBeenCalled();
    fireEvent.click(forkBtn);
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ reconcile: "fork" })),
    );
  });

  it("treats a flow with no stored scope as unscoped", () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow({ flow: { instanceType: "task", targetType: null, targetId: null, durationN: null, durationKind: null, windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false, rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null } })} />);
    expect(screen.getByRole("checkbox", { name: "flowScoped" })).not.toBeChecked();
  });

  it("does not save when the title is blank", () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow({ title: "   " })} />);
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    expect(defaultProps.onSave).not.toHaveBeenCalled();
  });
});

describe("FlowEditorModal — keyboard", () => {
  it("closes on Escape", () => {
    render(<FlowEditorModal {...defaultProps} />);
    fireEvent.keyDown(screen.getByDisplayValue("Ship a feature"), { key: "Escape" });
    expect(defaultProps.onClose).toHaveBeenCalledTimes(1);
  });
});

describe("FlowEditorModal — target display", () => {
  const flowWith = (targetType: string, targetNumber: number) => ({
    instanceType: "task" as const, targetType, targetId: storedRowId(targetNumber),
    durationN: 2, durationKind: "week", windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false, rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null,
  });

  it("resolves a domain-table target (project) to its title, not #id", () => {
    const project: MindmapNode = {
      id: `domain-${storedRowId(9)}`, kind: "project", title: "Platform", position: 0, tagIds: [], children: [],
    };
    render(
      <FlowEditorModal
        {...defaultProps}
        node={mkFlow({ flow: flowWith("project", 9) })}
        availableTargets={[...TARGETS, project]}
      />,
    );
    expect(screen.getByText("Platform")).toBeInTheDocument();
    expect(screen.queryByText("#9")).not.toBeInTheDocument();
  });

  it("hides the target search once a target is selected", () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow({ flow: flowWith("goal", 7) })} />);
    expect(screen.getByText("Backend Revamp")).toBeInTheDocument(); // the chip
    expect(screen.queryByPlaceholderText("placeholderTargetSearch")).not.toBeInTheDocument();
  });

  // An empty target is not "no target": it means "follow my parent", so the field shows the parent
  // as its inherited value — and still offers the search, because it can be overridden.
  it("shows the parent as the inherited target when none is set", () => {
    render(
      <FlowEditorModal
        {...defaultProps}
        inheritedTarget={{ kind: "domain", id: storedRowId(4), title: "Health" }}
      />,
    );
    expect(screen.getByText("Health")).toBeInTheDocument();
    expect(screen.getByText("targetInherited")).toBeInTheDocument();
    expect(screen.getByPlaceholderText("placeholderTargetSearch")).toBeInTheDocument();
  });

  it("shows the explicit target instead of the inherited parent", () => {
    render(
      <FlowEditorModal
        {...defaultProps}
        node={mkFlow({ flow: flowWith("goal", 7) })}
        inheritedTarget={{ kind: "domain", id: storedRowId(4), title: "Health" }}
      />,
    );
    expect(screen.getByText("Backend Revamp")).toBeInTheDocument();
    expect(screen.queryByText("Health")).not.toBeInTheDocument();
    expect(screen.queryByText("targetInherited")).not.toBeInTheDocument();
  });

  it("falls back to the inherited parent when the explicit target is removed", () => {
    render(
      <FlowEditorModal
        {...defaultProps}
        node={mkFlow({ flow: flowWith("goal", 7) })}
        inheritedTarget={{ kind: "domain", id: storedRowId(4), title: "Health" }}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "×" }));
    expect(screen.getByText("Health")).toBeInTheDocument();
    expect(screen.getByText("targetInherited")).toBeInTheDocument();
  });
});

describe("FlowEditorModal — a commitment Habit's Verdict Window", () => {
  /** A daily commitment flow, the shape a nightly rule takes. */
  function mkCommitmentFlow(over: Partial<NonNullable<MindmapNode["flow"]>> = {}): MindmapNode {
    return mkFlow({
      title: "Asleep by 23:00",
      flow: {
        instanceType: "commitment", targetType: null, targetId: null,
        durationN: 1, durationKind: "day",
        windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false,
        rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null,
        verdictWindowN: null, verdictWindowKind: null,
        ...over,
      },
    });
  }

  it("offers Commitment as an Instance Type, so a nightly rule can be made at all", () => {
    render(<FlowEditorModal {...defaultProps} />);
    expect(screen.getByRole("button", { name: "nodeKinds:commitment" })).toBeInTheDocument();
  });

  it("shows the Verdict Window only on a commitment flow — nothing else has a verdict to bound", () => {
    const { unmount } = render(<FlowEditorModal {...defaultProps} />);
    expect(screen.queryByText("fieldVerdictWindow")).not.toBeInTheDocument();
    unmount();
    render(<FlowEditorModal {...defaultProps} node={mkCommitmentFlow()} />);
    expect(screen.getByText("fieldVerdictWindow")).toBeInTheDocument();
  });

  it("offers no Verdict Window on an Interval Habit, whose instance stays open until answered", async () => {
    vi.mocked(getFlowRecurrence).mockResolvedValueOnce({
      flow_id: storedRowId(1), start_scope_id: testKey(1), gap_n: null, gap_kind: null, end_scope_id: null,
      clock: "interval", miss_policy: null, cooldown_n: null, cooldown_kind: null,
    });
    render(<FlowEditorModal {...defaultProps} node={mkCommitmentFlow()} />);
    await waitFor(() => expect(screen.queryByText("fieldVerdictWindow")).not.toBeInTheDocument());
  });

  it("pre-fills the window the Habit already carries", () => {
    render(
      <FlowEditorModal
        {...defaultProps}
        node={mkCommitmentFlow({ verdictWindowN: 2, verdictWindowKind: "day" })}
      />,
    );
    expect(screen.getByDisplayValue("2")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "kindDay" })).toHaveClass(/statusPillActive/);
  });

  it("saves a window set on a commitment flow", async () => {
    render(<FlowEditorModal {...defaultProps} node={mkCommitmentFlow()} />);
    fireEvent.change(screen.getByLabelText("fieldVerdictWindow"), { target: { value: "3" } });
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ verdictWindowN: 3, verdictWindowKind: "day" }),
      ),
    );
  });

  it("clears the window when the flow stops being a commitment one", async () => {
    // Otherwise the row would keep a window nothing would ever read, and reading it back later
    // would make a task Habit look like it had one.
    render(
      <FlowEditorModal
        {...defaultProps}
        node={mkCommitmentFlow({ verdictWindowN: 2, verdictWindowKind: "day" })}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "nodeKinds:task" }));
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ verdictWindowN: null, verdictWindowKind: null, instanceType: "task" }),
      ),
    );
  });

  it("offers no root Plan on a commitment flow — the window is the commitment", async () => {
    render(<FlowEditorModal {...defaultProps} node={mkCommitmentFlow()} />);
    expect(screen.queryByText("fieldRootPlan")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(
        expect.objectContaining({ rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null }),
      ),
    );
  });
});

/*
 * Escape is handled by a React `onKeyDown` on the dialog element, so it only fires while focus is
 * already inside the dialog. These press it with no Tab and no click first — the state the modal is
 * actually in the instant it opens — which is the one case a `fireEvent.keyDown` aimed at the input
 * cannot show.
 */
describe("FlowEditorModal — focus on open", () => {
  it("puts focus inside the dialog when it opens", () => {
    render(<FlowEditorModal {...defaultProps} />);
    expect(screen.getByLabelText("fieldTitle")).toHaveFocus();
  });

  it("closes on an Escape pressed the moment it opens, with no Tab or click first", async () => {
    const user = userEvent.setup();
    render(<FlowEditorModal {...defaultProps} />);
    await user.keyboard("{Escape}");
    expect(defaultProps.onClose).toHaveBeenCalledTimes(1);
  });
});

describe("FlowEditorModal — the Archived switch", () => {
  const habit = (isArchived: boolean) =>
    mkFlow({ flow: { ...mkFlow().flow!, isHabit: true, isArchived } });
  const RECURRENCE: FlowRecurrence = {
    flow_id: storedRowId(1), start_scope_id: testKey(1), gap_n: null, gap_kind: null,
    end_scope_id: null, clock: "window", miss_policy: "archive", cooldown_n: null, cooldown_kind: null,
  };

  async function open(node: MindmapNode) {
    render(<FlowEditorModal {...defaultProps} node={node} />);
    await waitFor(() => expect(getFlowRecurrence).toHaveBeenCalled());
  }

  it("is not offered on a plain Flow", async () => {
    render(<FlowEditorModal {...defaultProps} node={mkFlow()} />);
    await userEvent.click(screen.getByRole("button", { name: /advanced/ }));
    expect(screen.queryByText("fieldArchived")).not.toBeInTheDocument();
  });

  it("saves a Habit switched on", async () => {
    vi.mocked(getFlowRecurrence).mockResolvedValue(RECURRENCE);
    await open(habit(false));
    await userEvent.click(screen.getByRole("button", { name: /advanced/ }));
    await userEvent.click(await screen.findByRole("checkbox", { name: "archivedOff" }));
    await userEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ archived: true })),
    );
  });

  it("opens Advanced on an archived Habit and saves it switched off", async () => {
    vi.mocked(getFlowRecurrence).mockResolvedValue(RECURRENCE);
    await open(habit(true));
    await userEvent.click(await screen.findByRole("checkbox", { name: "archivedOn" }));
    await userEvent.click(screen.getByRole("button", { name: "save" }));
    await waitFor(() =>
      expect(defaultProps.onSave).toHaveBeenCalledWith(expect.objectContaining({ archived: false })),
    );
  });
});

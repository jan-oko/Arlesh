import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import CardToast from "@/components/BoardSearch/CardToast";
import CommitmentRow from "@/components/ListView/CommitmentRow";
import ExpectationRow from "@/components/ListView/ExpectationRow";
import PathHeaderRow from "@/components/ListView/PathHeaderRow";
import TaskRow from "@/components/ListView/TaskRow";
import MindmapNode from "@/components/MindmapNode/MindmapNode";
import PlanTaskCard from "@/components/PlanView/PlanTaskCard";
import StepCard from "@/components/StepsView/StepCard";
import ZenJudgedCard from "@/components/ZenView/ZenJudgedCard";
import ZenStripCard from "@/components/ZenView/ZenStripCard";
import ZenTaskCard from "@/components/ZenView/ZenTaskCard";
import { useBoardStore } from "@/stores/use-board-store";
import { storedRowId } from "@/test/stored-id";
import type { MindmapNode as Node, NodeKind } from "@/utils/tree-layout";

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("@/hooks/use-tag-names", () => ({ useTagNames: () => new Map() }));
vi.mock("@/hooks/use-scope-range-label", () => ({ useScopeRangeLabel: () => null }));

const MINE = storedRowId(1);
const noop = (): void => {};
const TEXT = { title: 22, path: 13, badge: 17, padding: 24, titleLines: 3 };

const node = (kind: NodeKind, rowId = MINE, children: Node[] = []): Node => ({
  id: `${kind}-${rowId}`, rowId, kind, title: kind, position: 0, tagIds: [], children,
});

const listRow = (kind: NodeKind) => ({
  node: node(kind), ancestors: [], goalRef: null, goalStatus: null, projectRef: null, projectStatus: null,
  dependencyRefs: [], isBlocked: false, isAgentic: false, isAsynchronous: false, heldByBlockedAncestor: false,
  hasPrivateAncestor: false, scopeTokens: [],
});

const rowProps = { isSelected: false, visibleDepth: 0, isFocusExempt: false, onSelect: noop, onOpenEditor: noop, onAddTagFilter: noop };
const stepProps = {
  path: [], aspectColor: undefined, cardHeight: 280, isHeader: false, isSelected: false, counts: null,
  onSelect: noop, onDescend: noop, onOpenEditor: undefined, isEditingTitle: false, onCommitTitle: noop,
  onCancelTitleEdit: noop,
};

const drawings: [string, () => ReactElement][] = [
  ["the Mindmap node", () => (
    <svg>
      <MindmapNode
        node={node("task")} parentKind={null} position={{ x: 0, y: 0, depth: 1 }} isSelected={false}
        isFocusExempt={false} isCollapsed={false} isDragTarget={false} hasClipboard={false} isEditing={false}
        onSelect={noop} onDoubleClick={noop} onCommitEdit={noop} onCancelEdit={noop} onContextAction={noop}
        onDragStart={noop}
      />
    </svg>
  )],
  ["a List task row", () => (
    <TaskRow {...rowProps} row={listRow("task")} isEditingTitle={false} showOverdueBorder onCycleStatus={noop}
      onCommitTitle={noop} onCancelTitleEdit={noop} />
  )],
  ["a List commitment row", () => <CommitmentRow {...rowProps} row={listRow("commitment")} onCycleVerdict={noop} />],
  ["a List wait row", () => <ExpectationRow {...rowProps} row={listRow("expectation")} onToggleRelease={noop} />],
  ["a path header", () => (
    <PathHeaderRow segments={[node("goal")]} onEnterSubtree={noop} onFilterByAntecedent={noop} onCreateTask={null} />
  )],
  ["a Steps card", () => <StepCard {...stepProps} node={node("goal")} />],
  ["an Info bullet on a Steps card", () => <StepCard {...stepProps} node={node("goal", storedRowId(2), [node("info")])} />],
  ["a Plan card", () => (
    <PlanTaskCard row={listRow("task")} isSelected={false} direction={null} showPath={false} onSelect={noop}
      onMove={noop} onOpenEditor={noop} nativeDrag={false} onDragStart={noop} />
  )],
  ["a Zen card", () => (
    <ZenTaskCard row={listRow("task")} corners="" width={440} height={null} text={TEXT} showBadges showOverdueBorder
      isSelected={false} isFocusExempt={false} isEditingTitle={false} onSelect={noop} onOpenEditor={noop}
      onCommitTitle={noop} onCancelTitleEdit={noop} onCycleStatus={noop} />
  )],
  ["a Zen strip card", () => (
    <ZenStripCard node={node("commitment")} renderGlyph={() => null} isSelected={false} isFocusExempt={false}
      onSelect={noop} onOpenEditor={noop} onStepGlyph={noop} stepLabel="step" />
  )],
  ["a judged card", () => (
    <ZenJudgedCard node={node("expectation")} path={[]} width={440} text={TEXT} renderGlyph={() => null}
      onStep={noop} stepLabel="step" onOpenEditor={noop} />
  )],
  ["the card toast", () => <CardToast node={node("task")} onDismiss={noop} />],
];

describe("a node with a change that is not finished", () => {
  beforeEach(() => useBoardStore.setState({ unfinished: new Set() }));

  it.each(drawings)("is marked once on %s", (_, draw) => {
    useBoardStore.setState({ unfinished: new Set([MINE]) });
    render(draw());

    expect(screen.getAllByRole("img", { name: "pendingChange" })).toHaveLength(1);
  });

  it.each(drawings)("is not marked on %s once finished", (_, draw) => {
    render(draw());

    expect(screen.queryByRole("img", { name: "pendingChange" })).toBeNull();
  });
});

/** The drawings that are cards: the ring goes in the card's corner, not after its title. */
const cards = drawings.filter(([name]) =>
  ["a Steps card", "a Plan card", "a Zen card", "a Zen strip card", "a judged card", "the card toast"].includes(name));

describe("the ring on a card", () => {
  it.each(cards)("sits in the corner of %s", (_, draw) => {
    useBoardStore.setState({ unfinished: new Set([MINE]) });
    render(draw());

    expect(screen.getByRole("img", { name: "pendingChange" }).className).toMatch(/corner/);
  });
});

/** Whether `after` comes later than `before` in the document. */
const follows = (before: Element, after: Element): boolean =>
  (before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

/** The List rows that draw badges, each with a node that has two of them. */
const badged = { ...node("task"), asynchronous: true, backlogged: true };
const badgedRows: [string, () => ReactElement][] = [
  ["a List task row", () => (
    <TaskRow {...rowProps} row={{ ...listRow("task"), node: badged }} isEditingTitle={false} showOverdueBorder
      onCycleStatus={noop} onCommitTitle={noop} onCancelTitleEdit={noop} />
  )],
  ["a List commitment row", () => (
    <CommitmentRow {...rowProps} row={{ ...listRow("commitment"), node: badged }} onCycleVerdict={noop} />
  )],
  ["a List wait row", () => (
    <ExpectationRow {...rowProps} row={{ ...listRow("expectation"), node: badged }} onToggleRelease={noop} />
  )],
];

describe("the ring in a List row", () => {
  beforeEach(() => useBoardStore.setState({ unfinished: new Set([MINE]) }));

  it.each(badgedRows)("comes after the title and the badges, in line with them, on %s", (_, draw) => {
    render(draw());
    const title = screen.getByRole("button", { name: badged.title });
    const badges = screen.getByRole("group", { name: "row" });
    const ring = screen.getByRole("img", { name: "pendingChange" });

    expect(follows(title, badges)).toBe(true);
    expect(ring.parentElement).toBe(badges);
    expect(badges.lastElementChild).toBe(ring);
  });

  it.each(drawings.filter(([name]) => badgedRows.some(([row]) => row === name)))(
    "comes straight after the title where there are no badges, on %s", (_, draw) => {
      render(draw());
      const ring = screen.getByRole("img", { name: "pendingChange" });

      expect(screen.queryByRole("group", { name: "row" })).toBeNull();
      expect(follows(screen.getByRole("button", { name: /^(task|commitment|expectation)$/ }), ring)).toBe(true);
    });
});

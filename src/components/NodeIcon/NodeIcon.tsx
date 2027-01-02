import type { NodeKind } from "@/utils/tree-layout";
import type { Verdict } from "@/api/verdict";
import { commitmentGlyphState } from "@/utils/commitment-glyph";
import DomainIcon from "./DomainIcon";
import ProjectIcon from "./ProjectIcon";
import GoalIcon from "./GoalIcon";
import TagIcon from "./TagIcon";
import TaskIcon from "./TaskIcon";
import CommitmentIcon from "./CommitmentIcon";
import ExpectationIcon from "./ExpectationIcon";
import InfoIcon from "./InfoIcon";
import FlowIcon from "./FlowIcon";
import HabitIcon from "./HabitIcon";
import HabitGroupIcon from "./HabitGroupIcon";
import { isFlowItemType } from "@/api/flows";
import { flowMarkLayout } from "./flow-mark";

interface Props {
  kind: NodeKind;
  status: string | undefined;
  /** A Commitment's recorded verdict, which the shield is drawn from. */
  verdict?: Verdict | undefined;
  /** A Commitment whose Verdict Window ran out before anything was recorded (the load's fact). */
  expired?: boolean | undefined;
  isBlocked: boolean;
  /** A Flow that is a Habit, or an item of one. */
  isHabit: boolean;
  /** A Task that consists of its sub-items: its glyph's outer ring is dashed. */
  compound?: boolean | undefined;
  cx: number;
  cy: number;
  r: number;
  color: string;
  opacity: number;
}

/**
 * A node's icon, drawn into the caller's `svg` around `(cx, cy)`. A Flow item's carries a little Flow
 * or Habit icon above it, the pair centred on that point.
 */
export default function NodeIcon(props: Props) {
  const { kind, isHabit, cx, cy, r, color, opacity } = props;
  if (!isFlowItemType(kind)) return <KindIcon {...props} />;
  const layout = flowMarkLayout(r);
  const Mark = isHabit ? HabitIcon : FlowIcon;
  return (
    <>
      <g data-flow-mark={isHabit ? "habit" : "flow"} transform={`translate(0 ${layout.markOffset})`}>
        <Mark cx={cx} cy={cy} r={layout.markRadius} color={color} opacity={opacity} weight={layout.markWeight} />
      </g>
      <g data-flow-own-icon="" transform={`translate(0 ${layout.ownOffset})`}>
        <KindIcon {...props} />
      </g>
    </>
  );
}

/** The icon the node's kind alone has. */
function KindIcon({ kind, status, verdict, expired = false, isBlocked, isHabit, compound = false, cx, cy, r, color, opacity }: Props) {
  if (kind === "aspect") return null;
  if (kind === "domain") return <DomainIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  if (kind === "project") return <ProjectIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  if (kind === "goal") return <GoalIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} isBlocked={isBlocked} />;
  if (kind === "tag") return <TagIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  if (kind === "info") return <InfoIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  if (kind === "task") return <TaskIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} isBlocked={isBlocked} compound={compound} />;
  if (kind === "commitment") {
    return <CommitmentIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} state={commitmentGlyphState(verdict, expired)} />;
  }
  if (kind === "expectation") {
    return <ExpectationIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} />;
  }
  if (kind === "flow") {
    return isHabit
      ? <HabitIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />
      : <FlowIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  }
  // A folded run of passed Habit iterations: stacked bars, not another cycle.
  if (kind === "habit_group") return <HabitGroupIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} />;
  // Flow items are templates for goals/tasks — reuse their icons.
  if (kind === "flow_goal") return <GoalIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} />;
  if (kind === "flow_task") return <TaskIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} isBlocked={isBlocked} />;
  if (kind === "flow_commitment") {
    return <CommitmentIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} state={commitmentGlyphState(verdict, expired)} />;
  }
  if (kind === "flow_expectation") {
    return <ExpectationIcon cx={cx} cy={cy} r={r} color={color} opacity={opacity} status={status} />;
  }
  const _exhaustive: never = kind;
  throw new Error(`NodeIcon: unhandled kind "${String(_exhaustive)}"`);
}

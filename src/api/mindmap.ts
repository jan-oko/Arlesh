import { invoke } from "./gesture";
import type { BoardRevision } from "@/api/board";
import type { Domain } from "@/api/domains";
import type { Goal } from "@/api/goals";
import type { Task, TaskDependencyEdge, TaskStatus } from "@/api/tasks";
import type { Commitment } from "@/api/commitments";
import type { Expectation } from "@/api/expectations";
import type { AnswerDraft } from "@/api/answer-drafts";
import type { SavedTab } from "@/api/saved-tabs";
import type { Info } from "@/api/infos";
import type { BlockReason } from "@/api/block-reasons";
import type {
  Flow, FlowGoal, FlowTask, FlowCommitment, FlowExpectation, FlowItemCycle, FlowDependency, TargetRef,
} from "@/api/flows";
import type { ItemLifecycle } from "@/api/scope-lifecycle";
import type { RowId } from "@/api/node-id";
import type { TimeScope } from "@/api/time-scope";

/** Why a status cannot be chosen on a Task: it is below the floor its sub-items derive, or Done is
 * chosen while a sub-item is open. A Compound Task takes no status at all, which its own flag says
 * (`tasks::rules::gestures::StatusBlock`). */
export type StatusBlock = "compound" | "below_sub_items" | "open_sub_items";

/** One status an editor may not offer on a Task, and why. */
export interface StatusBlockFact {
  status: TaskStatus;
  block: StatusBlock;
}

/** A dependency a Task is blocked by: its target, not Done, Achieved or released yet. */
export interface DependencyBlock {
  /** What is depended on. */
  kind: "task" | "goal" | "expectation";
  /** The target's row id. */
  id: RowId;
  /** The target's short id, when the board has one for it. */
  short_id?: string;
  /** The target's title. */
  title: string;
}

/**
 * What a Task's sub-items say about it: the status they make it read at least (`floor`) and how
 * many of them are not Done (`open`). Mirrors the Rust wire shape (`SubItemsWire` in
 * `crates/arlesh-rules`).
 */
export interface SubItemsWire {
  floor: "todo" | "in_progress" | "started" | "done";
  open: number;
}

/**
 * What the board says about one node beyond its own row — worked out by the backend's rules, so
 * the app reads it rather than working it out (ADR 0010). Each field is absent at its default.
 */
export interface NodeFacts {
  /** Whether the node's ancestors read as Agentic: the nearest flag above it, else not. */
  inherited_agentic?: boolean;
  /** The Time Scope the node inherits: the nearest scoped ancestor's. */
  inherited_time_scope?: TimeScope;
  /** The Plan a Task takes from above: its parent's effective Plan, clipped to its own Time Scope.
   * Sent whether or not it has a Plan of its own — what it reads with none, and what an own Plan
   * must sit inside. */
  inherited_plan?: TimeScope;
  /** The node an inherited Plan comes from, keyed as the board keys it (`task-12`). */
  plan_source?: string;
  /** That node's short id. */
  plan_source_short_id?: string;
  /** The plan rule a Task breaks, as an undo or older data can leave one: its own Plan leaves the one it
   * inherits, or the Plan above it does not meet its window. */
  plan_conflict?: PlanConflict;
  /** The dependencies a Task is blocked by, in edge order. */
  dependency_blocks?: DependencyBlock[];
  /** The open agentic question beneath a Task — the wait that makes it read Review. */
  open_question?: RowId;
  /** Every open agentic question or review beneath a Task, in position order. */
  open_questions?: RowId[];
  /** The open questions among `open_questions` that are staged: an answer written, not yet sent.
   * The wait still reads Review. */
  staged_questions?: RowId[];
  /** Whether a Commitment's Verdict Window ran out before anything was recorded. */
  expired?: boolean;
  /** Whether a Task reads In Progress (Doing) only from its sub-items rather than a status held by
   * hand: a Compound Task, or a parent raised to it. */
  derived_in_progress?: boolean;
  /** What a Task's sub-items say about it, when they say anything: the status they make it read at
   * least, and how many of them are not Done. */
  sub_items?: SubItemsWire;
  /** The statuses a Task's sub-items forbid the editors to offer, each with why. Compound is not
   * listed: it is the Task's own flag, and blocks every status. */
  status_blocks?: StatusBlockFact[];
  /** Whether this node, depended on, no longer holds its dependents back: a Task Done, a Goal
   * Achieved, a wait no longer pending. */
  met?: boolean;
  /** The title of the MCP root the node is seen through, when the MCP can see it. */
  mcp_visible_via?: string;
  /** What the row may be done to, when its origin turns anything off (a Habit occurrence, a
   * derived wait). Absent, everything is allowed. */
  capabilities?: NodeCapabilities;
}

/** A plan rule a Task breaks (`tasks::rules::plan_inheritance::PlanConflict`). */
export type PlanConflict = "parent_plan" | "empty";

/** What a row may be done to, as the backend decides it (`nodes::rules::capabilities`). */
export interface NodeCapabilities {
  delete: boolean;
  copy: boolean;
  drag: boolean;
  /** Whether a Task may be switched to Compound. */
  compound: boolean;
  /** Whether a Task may be given a prerequisite. */
  dependencies: boolean;
}

/** What the agents are doing on the whole board, counted, as the load sends it. */
export interface AgentActivityCounts {
  /** Agentic Tasks that read Review: On Agent, with the agent's question open for the user. */
  review: number;
  /** Pending agentic waits on something other than the user — CI, say. */
  waits: number;
  /** Agentic Tasks an agent holds, with nothing asked of the user: On Agent. */
  on_agent: number;
  /** Open questions and reviews on the whole board with a staged answer: what one Send sends.
   * Absent when none. */
  staged?: number;
}

/**
 * Whether one flow's Habit occurrences were derived, or the failure that stood in for them.
 * Discriminated on `outcome`. The occurrences themselves are ordinary rows in `tasks`, `goals`
 * and `commitments`; a flow that is not a Habit simply loads with none.
 */
export type FlowHabitResult =
  | { outcome: "loaded" }
  | { outcome: "failed"; message: string };

/**
 * One flow's Habit payload, tagged with the flow it belongs to. Entries arrive in the same order
 * as `MindmapLoad.flows`; `flow_id` is carried anyway so a consumer can key by it.
 */
export interface FlowHabitEntry {
  flow_id: string;
  flow_title: string;
  result: FlowHabitResult;
}

/**
 * Everything one mindmap render reads. Each row list is what the equivalent single-resource
 * command returns; the tree is still built in the frontend. `facts` and `agent_activity` are what
 * the backend's rules say about the board beside the rows.
 */
export interface MindmapLoad {
  domains: Domain[];
  goals: Goal[];
  tasks: Task[];
  commitments: Commitment[];
  /** Every expectation, stored and derived — a Task's spawned wait and a delegated Task's wait
   * are rows here. A wait's check tasks are rows of `tasks`. */
  expectations: Expectation[];
  infos: Info[];
  flows: Flow[];
  flow_goals: FlowGoal[];
  flow_tasks: FlowTask[];
  flow_commitments: FlowCommitment[];
  flow_expectations: FlowExpectation[];
  flow_cycles: FlowItemCycle[];
  flow_dependencies: FlowDependency[];
  block_reasons: BlockReason[];
  task_dependencies: TaskDependencyEdge[];
  flow_instance_nodes: TargetRef[];
  lifecycles: ItemLifecycle[];
  /** One entry per flow, in `flows` order: whether its Habit occurrences were derived. */
  habits: FlowHabitEntry[];
  /** Each Task's, Goal's, Commitment's and wait's short id on the whole board, keyed `task-12` /
   * `expectation-3` — what a "Blocked by …" reason names its target by. */
  short_ids?: Record<string, string>;
  /** What the board says about each node beyond its row, keyed as `short_ids` is. */
  facts?: Record<string, NodeFacts>;
  /** What the agents are doing on the whole board. */
  agent_activity?: AgentActivityCounts;
  /** Every staged answer (ADR 0021). Absent when none is staged. Only the app's board carries them:
   * an agent never sees a draft. */
  answer_drafts?: AnswerDraft[];
  /** Every Saved Tab (ADR 0023), each with its place in the user's order. Absent when none is
   * saved. Only the app's board carries them: an agent never sees one. */
  saved_tabs?: SavedTab[];
}

/**
 * The latest published board, with which publication it is: what a window takes in first, after a
 * gap in the events, a new run of the producer, a hash mismatch, and when a wait for its own write
 * runs out (ADR 0020). `load` is the board as the producer wrote it; the rest is absent for a
 * server that predates changed nodes, and the window then treats every event as a reload.
 */
export interface CurrentBoard {
  load: MindmapLoad;
  /** The run and revision the publication holds at least. */
  revision?: BoardRevision;
  /** The publication's number within its run. */
  seq?: number;
  /** The instant the board was derived at: what "now" means on it. */
  now?: string;
  /** The board hash the publication carries. */
  hash?: number;
}

/**
 * Loads the whole mindmap in one round trip: the latest board the backend published. It derives
 * nothing: the producer derived it after the last write, or at the last minute's tick, at its own
 * clock.
 *
 * One flow's Habit derivation failing does not fail the load: that flow's entry carries the
 * failure and everything else still arrives.
 */
export async function loadMindmap(): Promise<CurrentBoard> {
  return invoke<CurrentBoard>("load_mindmap");
}

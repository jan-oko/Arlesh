import type { TFunction } from "i18next";

/**
 * What each kind of change is called where it is listed as not saved. The kinds are the backend's
 * (`conformance/change-names.json`): a port method's name, or a gesture's. A gesture the undo
 * already names is called what the undo calls it. `change-names.test.ts` fails for a kind with no
 * name here.
 */

/** Kinds whose name counts the nodes, and so says no title. */
export const COUNTED_CHANGES = {
  paste: "undo:gestures.paste",
  "move-node": "undo:gestures.move",
  "plan-tasks": "undo:gestures.plan",
  "plan-move": "undo:gestures.plan",
  "unplan-tasks": "undo:gestures.unplan",
  delete_nodes: "undo:gestures.delete",
  send_answer_drafts: "undo:gestures.sendAnswers",
  "archive-nodes": "stuck:changes.archive_nodes",
} as const;

/** Kinds of one node, which is named after them. */
export const SINGLE_CHANGES = {
  "insert-parent": "undo:gestures.insertParent",
  "save-task": "undo:gestures.editTask",
  "save-goal": "undo:gestures.editGoal",
  "save-commitment": "undo:gestures.editCommitment",
  "save-project": "undo:gestures.editProject",
  "save-wait": "stuck:changes.save_wait",
  "save-flow": "stuck:changes.save_flow",
  "save-flow-item": "undo:gestures.editFlowItem",
  "new-flow": "undo:gestures.newFlow",
  add_task_dependency: "undo:gestures.addDependency",
  remove_task_dependency: "stuck:changes.remove_dependency",
  add_mcp_root: "stuck:changes.add_mcp_root",
  remove_mcp_root: "stuck:changes.remove_mcp_root",
  issue_agent_pin: "stuck:changes.issue_agent_pin",
  apply_agent_action: "stuck:changes.apply_agent_action",
  set_agent_account_locked: "stuck:changes.set_agent_account_locked",
  set_block_reasons: "stuck:changes.set_block_reasons",
  create_commitment: "stuck:changes.create_commitment",
  update_commitment: "stuck:changes.update_commitment",
  delete_commitment: "stuck:changes.delete_commitment",
  add_tag_to_commitment: "stuck:changes.add_tag",
  remove_tag_from_commitment: "stuck:changes.remove_tag",
  create_domain: "stuck:changes.create_domain",
  update_domain: "stuck:changes.update_domain",
  delete_domain: "stuck:changes.delete_domain",
  duplicate_domain: "stuck:changes.duplicate_domain",
  create_expectation: "stuck:changes.create_expectation",
  update_expectation: "stuck:changes.update_expectation",
  complete_expectation_check: "stuck:changes.complete_expectation_check",
  update_spawned_wait: "stuck:changes.update_spawned_wait",
  complete_spawned_wait_check: "stuck:changes.complete_spawned_wait_check",
  add_tag_to_expectation: "stuck:changes.add_tag",
  remove_tag_from_expectation: "stuck:changes.remove_tag",
  delete_expectation: "stuck:changes.delete_expectation",
  reopen_expectation_check: "stuck:changes.reopen_expectation_check",
  reopen_spawned_wait_check: "stuck:changes.reopen_spawned_wait_check",
  save_answer_draft: "stuck:changes.save_answer_draft",
  clear_answer_draft: "stuck:changes.clear_answer_draft",
  create_flow: "stuck:changes.create_flow",
  update_flow: "stuck:changes.update_flow",
  delete_flow: "stuck:changes.delete_flow",
  create_flow_goal: "stuck:changes.create_flow_item",
  create_flow_task: "stuck:changes.create_flow_item",
  create_flow_commitment: "stuck:changes.create_flow_item",
  create_flow_expectation: "stuck:changes.create_flow_item",
  update_flow_commitment: "undo:gestures.editFlowItem",
  update_flow_expectation: "undo:gestures.editFlowItem",
  update_flow_goal: "undo:gestures.editFlowItem",
  update_flow_task: "undo:gestures.editFlowItem",
  delete_flow_item: "stuck:changes.delete_flow_item",
  duplicate_flow_item: "stuck:changes.duplicate_flow_item",
  start_flow: "stuck:changes.start_flow",
  set_flow_recurrence: "stuck:changes.set_flow_recurrence",
  delete_flow_recurrence: "stuck:changes.delete_flow_recurrence",
  set_flow_item_cycles: "stuck:changes.set_flow_item_cycles",
  add_flow_dependency: "stuck:changes.add_flow_dependency",
  remove_flow_dependency: "stuck:changes.remove_flow_dependency",
  clear_habit_modifications: "stuck:changes.clear_habit_modifications",
  fork_flow: "stuck:changes.fork_flow",
  duplicate_flow: "stuck:changes.duplicate_flow",
  convert_to_flow: "stuck:changes.convert_to_flow",
  create_info: "stuck:changes.create_info",
  update_info: "stuck:changes.update_info",
  delete_info: "stuck:changes.delete_info",
  duplicate_info: "stuck:changes.duplicate_info",
  create_saved_tab: "stuck:changes.create_saved_tab",
  update_saved_tab: "stuck:changes.update_saved_tab",
  delete_saved_tab: "stuck:changes.delete_saved_tab",
  move_saved_tab: "stuck:changes.move_saved_tab",
  create_task: "stuck:changes.create_task",
  update_task: "stuck:changes.update_task",
  update_task_settling_plans: "stuck:changes.update_task",
  delete_task: "stuck:changes.delete_task",
  duplicate_task: "stuck:changes.duplicate_task",
  set_task_done_at: "stuck:changes.set_task_done_at",
  create_goal: "stuck:changes.create_goal",
  update_goal: "stuck:changes.update_goal",
  delete_goal: "stuck:changes.delete_goal",
  duplicate_goal: "stuck:changes.duplicate_goal",
  add_tag_to_task: "stuck:changes.add_tag",
  remove_tag_from_task: "stuck:changes.remove_tag",
  add_tag_to_goal: "stuck:changes.add_tag",
  remove_tag_from_goal: "stuck:changes.remove_tag",
  step_task_status: "stuck:changes.step_task_status",
  toggle_task_agentic: "stuck:changes.toggle_task_agentic",
  press_commitment_verdict: "stuck:changes.press_commitment_verdict",
  undo: "stuck:changes.undo",
  redo: "stuck:changes.redo",
} as const;

function isCounted(name: string): name is keyof typeof COUNTED_CHANGES {
  return Object.prototype.hasOwnProperty.call(COUNTED_CHANGES, name);
}

function isSingle(name: string): name is keyof typeof SINGLE_CHANGES {
  return Object.prototype.hasOwnProperty.call(SINGLE_CHANGES, name);
}

function capitalised(text: string): string {
  return text.charAt(0).toLocaleUpperCase() + text.slice(1);
}

/** A change as one line: what it does, and the node it does it to where that says more. */
export interface ChangeLabel {
  action: string;
  title: string | null;
}

/** The words for a change of kind `name`, of `count` nodes, whose node is titled `title`. */
export function changeLabel(
  t: TFunction<["stuck", "undo"]>, name: string, count: number, title: string | null,
): ChangeLabel {
  if (isCounted(name)) return { action: capitalised(t(COUNTED_CHANGES[name], { count })), title: null };
  const action = isSingle(name) ? t(SINGLE_CHANGES[name]) : t("stuck:unknown");
  return { action: capitalised(action), title };
}

/** A change as plain text, as the copied list has it. */
export function changeText(t: TFunction<["stuck", "undo"]>, { action, title }: ChangeLabel): string {
  return title === null ? action : `${t("stuck:titled", { change: action })} ${title}`;
}

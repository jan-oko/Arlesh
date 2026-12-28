# How Arlesh fits together: the model map

The agent-friendly mirror of the app's Help view, which draws the same map from
[`src/data/model-map.ts`](../src/data/model-map.ts). It has the same groups and cards,
in the same order, with fuller code pointers. It is a map, not the specification. The rules live in
[`SPEC.md`](../SPEC.md) and `docs/spec/`, and each card links to the section that owns its rules.

**Keep this file and the data files in step.** A pull request that adds, removes or changes the
meaning of a concept updates this file and `src/data/model-map.ts`, as it updates the spec (see
`AGENTS.md`).

Paths are relative to the repo root. `crates/arlesh-core/src/` (the core crate, where every domain
module lives; the desktop app's `commands/` stay in `src-tauri/src/`) is abbreviated to `rs:` and `src/` (the
frontend) to `ts:`.

## The pipeline

```
 Stored (SQLite)          Board load (derived, never stored)        Filters              Readers
 ───────────────          ───────────────────────────────────       ───────              ───────
 node rows by kind   ──►  1 scope lifecycles (Timing, Overdue)  ──►  presets        ──►  Views (you)
 parent tree              2 Habit occurrences, cooldown blocks       pills               Mindmap, List,
 Flow/Habit templates     3 waits, check tasks                       Rust + TS twins     Plan, Steps, Zen
 overlays                 4 compound status, Review                  shared corpus  ──►  MCP (agents)
 dependencies, reasons    5 blocks: reasons, deps, capacity                           roots, private,
 statuses, done instants                                                                 Agentic writes
        ▲                                                                                     │
        └──────────── edits write stored rows and overlays only, never a derived value ───────┘
        │
        └─► undo journal (SQL triggers on every journaled table)
```

The load is `rs:mindmap/mod.rs` (`load_within`, then `load_blocked` adds the blocks of the agents at capacity). The steps run in this order: `rs:tasks/scope_rules.rs::derive_all_scope_lifecycles`,
then `rs:nodes/table.rs::derive_habits`, which applies `rs:flows/occurrences.rs`,
`rs:flows/rules/cooldown.rs` and `rs:flows/compound_readings.rs`, then `rs:tasks/compound.rs::settle`,
which also draws the waits, then `rs:tasks/rules/archival.rs::inherit` (what lies beneath a hand
archive reads as archived), then `rs:tasks/rules/review.rs::derive`, then the agents' capacity blocks
(`rs:capacity/rules/blocks.rs`) and the compound block, and every Task's effective Plan last
(`rs:mindmap/rules/plans.rs`), once every row, Overdue flag and Archival is in. The MCP snapshot reads the same load (`rs:mcp/`).

## The derivation graph

The HTML page draws this as an interactive graph, and the app's Help view (F1) draws the same graph from the data file [`src/data/derivation-graph.ts`](../src/data/derivation-graph.ts), with selectable concepts and their cards. These tables are the mirror of it. Every edge is a value the code reads to compute
the state. Edges marked *(of another node)* read that value on a different node: a compound's
sub-items, or a dependency's target. All of these states are worked out on every board load and
never stored.

| Derived state | Reads | Rule | Code |
| --- | --- | --- | --- |
| **Timing** | Time Scope (own or inherited), now | Pending before the window, Active in it, Lapsed after it. Unscoped is Active. | `rs:tasks/rules/lifecycle.rs::derive_timing` |
| **Effective due** | explicit due, Time Scope, on scope exit, Backlog, Habit iteration (the clock's default) | Explicit due wins. Otherwise a backlogged Task has none. Otherwise the window under Keep Overdue and none under Archive. An occurrence's default comes from its clock: none under Window + Archive, its window otherwise. | `rs:tasks/rules/lifecycle.rs::effective_due`, `rs:flows/occurrences.rs::default_due` |
| **Effective Plan** | own Plan, Time Scope, Overdue, effective Plan *(of another node: the parent)*; a Habit's span against its target | Own Plan, else the parent's effective Plan clipped to the node's own window (a wait, a check task and an Overdue Task do not clip). Climbs through every kind. Empty when the two do not meet. Flags an own Plan outside the inherited one, and an empty one. | `rs:tasks/rules/plan_inheritance.rs`, `rs:mindmap/rules/plans.rs::audit`, `rs:flows/rules/span.rs` |
| **Plan position** | Effective Plan, now | Where the Task's effective Plan stands: ahead, current or past. | `rs:mindmap/rules/plans.rs::stamp_plan_timing` (lifecycle `plan_timing`), `rs:filters/rules.rs::is_planned_ahead` |
| **Agentic (inherited)** | own Agentic flag (and ancestors') | Own flag, else the nearest flagged ancestor's. | `rs:tasks/agentic.rs`, `rs:capacity/rules/blocks.rs::reads_agentic` |
| **Expired** | verdict, Verdict Window, Time Scope, now | Unresolved, and now is past window end plus the Verdict Window. | `rs:tasks/rules/lifecycle.rs::verdict_deadline`, `derive_commitment_state` |
| **Resolution** | Timing, status, on scope exit | Only once Lapsed: Completed if done, Missed if unfinished under Archive, none under Keep Overdue. | `rs:tasks/rules/lifecycle.rs::derive_resolution` |
| **Compound status** | compound flag and sub-items' statuses, verdicts and waits; Archived *(of another node)*; Agentic (own) | Done when every counted item is Done; else In Progress if any is; else Started if any is Started or Done; else To Do. Effectively archived items are not counted, except those archived by finishing. A Compound Task that reads as Agentic shows Done, Doing (any In Progress or Doing), Review (any Review), On Agent (any under way) or To Do, ignoring Done items. | `rs:tasks/compound.rs`, `rs:flows/compound_readings.rs` |
| **Parent status** | own status, Agentic (own), sub-items' statuses, verdicts and waits; Archived *(of another node)* | An ordinary Task that is not Compound and has sub-items reads its own status raised to what they say, by Compound's counting: In Progress if any is, else Started if any is Started or Done. Never Done by itself, never lowered, and a Done Task stays Done. An Agentic Task is not derived. | `rs:tasks/rules/compound.rs::parent_reading`, `rs:tasks/rules/compound.rs::derive` |
| **Agent at capacity** | agents' locks, accounts' locks, account usage reports, now | Locked by hand (agent or account), or a window of its account is at 100% and its reset still ahead. Lifts at the reset by itself. A Child Agent is at capacity exactly when its parent is. | `rs:agents/rules/usage.rs::cause` |
| **Review** | Agentic, status, agent waits (questions and reviews) | To Do or On Agent with a pending, live agentic question or review beneath it. | `rs:tasks/rules/review.rs::derive` |
| **Staged** | answer draft, Review's open questions (agentic, question, pending, live) | A wait with a draft that is an open question or review; a Task's staged waits are its open questions with a draft, and the Task is marked staged only when every one of its open questions and reviews is; a draft on any other wait is stale and marks nothing. | `rs:tasks/rules/answer_drafts.rs`, `rs:mindmap/rules/facts.rs` (`staged_questions`, `AgentActivity.staged`), `ts:utils/open-question.ts` |
| **Capacity block** | Agent at capacity, Claims, Agentic, status | The Task reads as Agentic, is not Done, and lies inside the active Claim of an Agent at capacity. There is no app-wide lock. | `rs:capacity/rules/blocks.rs::blocked_tasks` |
| **Archived** (as the presets read it) | stored Archival (a Task's or Commitment's hand archive, a wait's archive), Goal/Project status, a Domain's archive, a Habit's archive, Resolution, Expired, verdict and Timing (a Commitment settled), wait status and Timing, Habit iteration (Missed or Lapsed), Archived *(of another node: an ancestor put away)*, status (In Progress or Doing) | Effective Archival is Archived: a Completed or Missed Resolution forces it, or a Commitment is settled or Expired, or a wait is released with its window passed (or released with none), or it was set by hand — or it inherits from an ancestor put away (a hand-archived Task or Commitment, an archived Project or Domain), which a Task In Progress or Doing does not, nor what lies beneath it. An **archived Habit** (Archive & new) reads Archived, and so does each of its occurrences that is not finished, In Progress included. Delegation is not archival (2026-10-03): it has its own pill. | `rs:tasks/rules/lifecycle.rs::derive_archival`, `derive_expectation_state`, `derive_commitment_state`, `rs:tasks/rules/archival.rs::inherit`, `rs:filters/rules.rs::is_archived` |
| **Compound block** | compound status, Blocked *(of another node: its open sub-items)* | Every open counted item is blocked. A pending wait or Unresolved Commitment keeps it unblocked. | `rs:tasks/compound/blocked.rs` |
| **Habit iteration** | status of its occurrences, compound status, verdicts of its Commitment items, releases of its wait items, clock and miss policy, now | Resolved when every template occurrence is settled: done (a compound one by its derived status), a Commitment item's given a verdict, a wait item's released. Otherwise the clock decides: Lapsed (Archive), Missed and carried (Overdue), open and owed (Owed), or the one open Interval instance. | `rs:flows/occurrences.rs::resolutions`, `rs:flows/rules/habits.rs` |
| **Cooldown block** | Habit iteration (done instants, a verdict's or a release's among them), cooldown, clock, now | After an iteration is done, block the next iteration (under Owed, every open one) until the latest done instant plus the cooldown. | `rs:flows/rules/cooldown.rs::holds`, `rs:flows/occurrences.rs::done_instants` |
| **Overdue** | effective due, status, Archived (effective Archival), now | Unfinished, not effectively Archived, and now is at or past the due's end. | `rs:tasks/rules/lifecycle.rs::derive_overdue` |
| **Blocked** | block reasons, dependencies, status *(of another node: each dependency's target)*, capacity block, cooldown block, compound block | Any reason: one written by hand; a dependency on a Task not Done, a Goal not Achieved or a wait still Pending; or a derived block. | `rs:filters/facts.rs::index_blocked`, `rs:filters/rules.rs::is_blocked`, `rs:mindmap/rules/facts.rs` (the board's `dependency_blocks`) |

How the presets read them:

| Preset | Reads | Rule | Code |
| --- | --- | --- | --- |
| **Plan** | status, Archived, Backlog, Delegate, Delegated pill | Hides done Tasks, archived items, backlogged Tasks, and delegated Tasks unless the Delegated pill includes them. | `rs:filters/rules.rs::passes_plan`, `is_hidden_backlog`, `is_dropped_for_delegation` |
| **Start** | Timing, Overdue, Archived, Blocked, Plan position, status, Agentic, Review, On Agent pill, Backlog, Delegate, Delegated pill | Drops blocked subtrees (but not the child dependencies a block waits on), windows Pending or Lapsed unless Overdue, backlogged work, delegated work unless the Delegated pill includes it, Plans still ahead, and On Agent work unless the pill is on. Always keeps Review. | `rs:filters/rules.rs::passes_start`, `passes_agentic_start`, `gate_below`, `is_dropped_for_delegation` |
| **Do / Zen** | status, Agentic, Review, On Agent pill, Review pill | In Progress and Doing, Review always, Started and On Agent only when their switches ask. Zen drops Review unless its own Review pill is on. | `rs:filters/rules.rs::passes_do_status`, `rs:filters/zen.rs::contents` |
| **Backlog** | Backlog flag (own or an ancestor's) | Only what was deliberately set aside, with everything beneath it, archived items left out. The inverse of the other presets. | `rs:filters/rules.rs::passes_status` (`Preset::Backlog`) |

---

## 1. What's stored

### Node kinds
- **Is:** the kinds of node:
  - six fixed Aspects as roots, then Projects, Domains and Tags to organise;
  - Goals, which are desired states;
  - Tasks, which are actions;
  - Commitments, which are rules you keep or break;
  - Expectations, which are waits;
  - Infos, which are notes.
- **Why:** each kind answers a different question (do it, reach it, keep it, wait for it) and resolves its own way.
- **Without:** one "item" type with a flag per behaviour, where a Goal could be ticked off like a chore.
- **Lives:**
  - The domain subtypes share `domains` (`rs:domains/`). Tasks are in `rs:tasks/`, Commitments in `rs:tasks/commitments.rs`, Expectations in `rs:tasks/expectations.rs` and Infos in `rs:infos/`.
  - [ADR 0005](adr/0005-commitment-node-kind.md) covers the Commitment kind.
- **Spec:** [Resources](spec/resources.md).

### The parent tree
- **Is:** every node has exactly one parent, and the tree is the board.
- **Why:** windows, the Agentic flag, privacy and archival reach children through it, so a branch is set once.
- **Without:** every node carries its own context, and moving a branch means editing every row.
- **Lives:**
  - `parent_type` / `parent_id` on each kind's table. A domains-table parent is always spelled `domain`; its kind is the row's `subtype` (`rs:nodes/rules/parenting.rs`).
  - Ancestor climbs live in `rs:tasks/ancestry.rs`.
  - Frontend tree building lives in `ts:utils/mindmap-tree.ts`.
- **Spec:** [Resources](spec/resources.md), [Mindmap](spec/mindmap-view.md).

### Flows and Habits
- **Is:** a Flow is a template of Task, Goal, Commitment and wait items with relative Cycle Scopes and Plans; the items nest by the parenting table stored nodes obey. Starting it copies real, independent nodes. A Habit is a Flow with a Recurrence (`flow_recurrences`), whose instances are derived, never copied. A Habit can be archived, by its editor's Archived switch or by Archive & new (`flows.archived_at`): it and its unfinished occurrences read Archived, and it draws nothing after that day; switched off, it recurs again.
- **Why:** repeated structure without retyping it, and recurring work without a growing pile of rows.
- **Without:** weekly chores retyped every week, or the thousands of stored copies a daily habit would leave.
- **Lives:**
  - Templates live in `rs:flows/template.rs`, starting a flow in `rs:flows/mod.rs` and cycles in `rs:flows/cycles.rs`.
  - Tables: `flows`, `flow_tasks`, `flow_goals`, `flow_commitments`, `flow_expectations`, `flow_item_cycles`, `flow_dependencies` and `flow_recurrences` (migration 0094 added the Commitment and wait items).
  - Where an item may sit and what a wait item's first check is: `rs:flows/rules/items.rs`.
  - [ADR 0002](adr/0002-flow-habit-instance-materialization.md) covers how instances are materialised.
- **Spec:** [Flows](spec/flows.md), [Habits](spec/habits.md).

### Overlays
- **Is:** the difference between one derived row and its template: a status, a done time, any field edited on that one row. NULL inherits; a `*_set` flag marks an override *to* NULL.
- **Why:** storage grows with edits, not with elapsed weeks, and template edits still reach every untouched occurrence.
- **Without:** touching an occurrence would freeze a full copy, cut off from later template edits.
- **Lives:**
  - Tables: `task_overlays`, `goal_overlays`, `commitment_overlays` and `expectation_overlays`.
  - Relation differences are in `derived_children`, `derived_dependencies` and `derived_tags`.
  - Code: `rs:nodes/overlay.rs`, `rs:nodes/wait_overlay.rs` and `rs:flows/occurrence_edit.rs`.
- **Spec:** [Derived nodes § Overlays](spec/virtual-nodes.md#overlays).

### Answer draft
- **Is:** an answer to an agent's question, or a review's verdict with its note, written down and not yet sent. One row per wait (`answer_drafts`, keyed by the wait's id, stored or derived), stored on the server and synced to every device; the last save wins. A row means staged. Send releases every staged wait in one write and deletes the rows.
- **Why:** so an answer can wait for the others, and every agent wakes once for the whole batch.
- **Without:** each answer goes out as it is written, and agents act on half a set of answers.
- **Lives:**
  - Storage and operations: `rs:tasks/answer_drafts.rs`, `migrations/0110_answer_drafts.sql`; the rules in `rs:tasks/rules/answer_drafts.rs`.
  - The board carries the drafts as its own collection (`answer_drafts`) and the facts say which open questions are staged; agents read neither (`rs:mindmap/`, `rs:mcp/`).
  - Frontend: `ts:hooks/use-answer-drafts.ts`, `ts:components/AnswerField/`.
- **Spec:** [Resources § Staged answers](spec/resources.md#staged-answers), [ADR 0021](adr/0021-staged-answers-sent-as-a-batch.md).

## 2. What's derived

### Derived nodes
- **Is:** rows that exist because something else does, each an ordinary row of its kind with an `origin`:
  - Habit occurrences (`habit`);
  - a wait's check tasks (`check`);
  - the wait an Asynchronous Task spawns when done (`spawned_wait`);
  - the wait a delegated Task has on its person (`delegation_wait`).
- **Why:** every view, filter and the MCP read one row shape, with no second code path.
- **Without:** each surface special-cases each source, and they drift.
- **Lives:**
  - `rs:nodes/origin.rs`, `rs:nodes/table.rs`, `rs:nodes/waits.rs`, `rs:flows/occurrences.rs` and `rs:tasks/waits.rs`.
  - What a row may be done to, by its origin: `rs:nodes/rules/capabilities.rs`, sent on the board's facts.
  - Frontend: `ts:utils/derived-wait.ts` and `ts:utils/capabilities.ts`.
  - [ADR 0008](adr/0008-virtual-node-tables.md) covers virtual node tables.
- **Spec:** [Derived nodes](spec/virtual-nodes.md).

### Two kinds of id
- **Is:** the two ids a node can have:
  - its **id** (also its **full id**): a UUID. A stored row's is chosen by whoever creates it (a client may send one; the server mints a UUIDv7 otherwise), and a row that predates UUID identity kept the UUID-v5 of `{kind}:{old row number}` it was always shown under. A derived row's is a version-8 UUID, the hash of its value key, so the id alone says stored or derived;
  - a **short id**, the shortest handle of at least three hex digits that no other visible node matches: the end of a time-ordered (version 7) id, the start of any other.
- **Why:** a client's Replica has to create rows whose ids match the server's, so the id cannot be an integer the server counts out; people still need a handle shorter than a UUID.
- **Without:** a number meaning three different things, and a client unable to name a row before the server has.
- **Lives:**
  - `rs:nodes/id.rs` (`NodeId`, `RowId`) and `rs:nodes/key.rs`; `rs:nodes/new_id.rs` mints UUIDv7s.
  - `rs:database/row_ids.rs` and migrations 0107 to 0109 (the one-time move from integers).
  - `rs:mcp/ids.rs` (`NodeNames`, `short_id_among`, `board_short_ids`).
  - Frontend: `ts:api/node-id.ts`, `ts:utils/uuid-v5.ts` and `ts:utils/node-identity.ts`.
- **Spec:** [MCP § Short ids](spec/mcp-server.md#short-ids), [Derived nodes](spec/virtual-nodes.md).

### Two status models
- **Is:** an ordinary Task is To Do, In Progress, Started or Done. A Task that reads as Agentic is To Do, On Agent, Review, Doing or Done. The two are separate types, stored in one column with disjoint spellings (`agentic_todo`, `on_agent`, `doing`, `agentic_done`).
- **Why:** the board has to say who holds the work. On Agent is the agent's; Doing is yours.
- **Without:** agent work reads as yours and fills Do and Zen.
- **Lives:**
  - `rs:tasks/model.rs` (`TaskStatus`, `AgenticStatus`, `Status`, `Status::is_done_db`).
  - What a click, `Enter` and `Alt+Enter` write: `rs:tasks/rules/gestures.rs`, through the `step_task_status` command.
  - Frontend: `ts:utils/status-mapping.ts`; its `convertedStatus` is pinned by `conformance/task-status.json`.
  - The kind is read from `rs:tasks/agentic.rs`.
- **Spec:** [Resources § Agentic statuses](spec/resources.md#agentic-statuses).

### Review
- **Is:** never set. A Task reads Review when it is To Do or On Agent with an open agentic question or **review** (`question: true`, pending, live) beneath it; a To Do one is a question asked before claiming (a Task with no Spec cannot be claimed), and its row stays To Do. Answering, which releases the wait, returns it to what its row holds (On Agent or To Do), whichever the verdict. A review is its own kind of agentic wait: a summary, links and hand tests from the agent, and a verdict (`approved` / `changes_requested`) plus a note from the user. One status serves both; the status row's icon differs (a question: a question mark; a review: a checked page).
- An answer can be **staged** (an answer draft) and sent with the others as one batch; the wait still reads Review, and agents never see a draft. See [Resources § Staged answers](spec/resources.md#staged-answers) and [ADR 0021](adr/0021-staged-answers-sent-as-a-batch.md).
- **Why:** it is the only way an agent hands work back, and the question or review says what you need to do. The app draws no agentic wait of its own: the Task shows it, and is where it is answered.
- **Without:** agent questions scatter as loose waits, and nothing on the Task says it is waiting on you.
- **Lives:**
  - `rs:tasks/rules/review.rs` (`derive`, `is_open_question`).
  - The board names each Task's open questions and reviews (`rs:mindmap/rules/facts.rs`, `open_questions`); `ts:utils/open-question.ts` finds those waits among the ones the Task holds off its tree, to draw and answer.
  - `rs:filters/rules.rs::is_agentic_wait` (and its `ts:utils/filter-tree.ts` mirror, pinned by `conformance/preset-filters.json`) keeps agentic waits out of every view.
  - The review's storage is `agentic_review` / `agentic_verdict` on `expectations` (`rs:tasks/expectations.rs`); the MCP side is `arlesh_waits.ask` and `raise_review`, in `rs:mcp/`.
- **Spec:** [Resources § Agentic statuses](spec/resources.md#agentic-statuses), [MCP § Agentic waits](spec/mcp-server.md#agentic-waits).

### Compound
- **Is:** a Task whose status is read off its whole subtree by a progress rule:
  - Done when everything counted is Done;
  - else In Progress if anything is;
  - else Started if anything is Started or Done;
  - else To Do.
  
  It is never stored, and manual status writes are refused. Habit occurrences can be compound too, and their derived status gates their iteration's resolution. A Compound Task that reads as Agentic shows the same tally in its own model: Doing, Review, On Agent or To Do, ignoring Done items.
  
  Any other ordinary Task with sub-items reads the same counting as a **floor**: its own status raised to Started or In Progress, never lowered, never Done by itself. It cannot be set Done while a counted item (a Backlogged child, a pending wait, an Unresolved Commitment) is not Done; a Task already Done stays Done. An Agentic Task's status says who holds it, so it is not derived unless it is Compound.
- **Why:** a Task that is the sum of its steps should never disagree with them, and a parent should not read To Do over work under way or Done over work left.
- **Without:** a parent reads Done while a step is open.
- **Lives:**
  - `rs:tasks/compound.rs` (`settle`, the shared rule; `require_closed`, the Done refusal) and `rs:tasks/rules/compound.rs` (the counting, the parent floor).
  - `rs:tasks/rules/gestures.rs::status_after` (the press refusals).
  - `rs:flows/compound_readings.rs` (the Habit pass, before classification).
  - Frontend: `ts:utils/compound.ts`.
- **Spec:** [Resources § Compound](spec/resources.md), [Habits § Added children](spec/habits.md).

## 3. Time

### Scopes and the 02:00 day
- **Is:** Season, Month, Week (Sunday to Saturday), Day, Part of Day and Exact windows. Each is named by a value key such as `{"kind":"week","date":"2026-09-20"}` and is never stored. Every canonical scope starts and ends at 02:00.
- **Why:** a Day must contain its own Night (22:00 to 02:00). A scope contains exactly its parts.
- **Without:** between midnight and 02:00 the Day says "today" while its Night says "yesterday", and everything derived from it flips early.
- **Lives:**
  - `rs:scopes/key.rs`, `rs:scopes/rules/derive.rs` and `rs:scopes/resolve.rs`.
  - Frontend: `ts:utils/scope-key.ts`, `ts:utils/scope-window.ts` and `ts:utils/scope-calendar.ts`.
  - The shared case file is `conformance/scope-keys.json`.
  - [ADR 0009](adr/0009-derived-scopes.md) covers derived scopes.
- **Spec:** [Time Scopes § The day boundary](spec/time-scopes.md#the-day-boundary), [§ Scopes are derived](spec/time-scopes.md#scopes-are-derived).

### Time Scope and Plan
- **Is:** a Time Scope is when something matters. A Plan is the slot you mean to do it in, inside that window. A null Time Scope inherits the nearest window above it. A Task with no Plan of its own inherits one too: its **effective Plan** is the nearest planned node's above it, clipped to its own window. Every reader uses it: Start, the Plan View, badges, the editor and the MCP.
- **Why:** "relevant this month" and "doing it Tuesday morning" are different facts that change at different rates.
- **Without:** either everything is scheduled rigidly, or nothing knows when it stops mattering.
- **Lives:**
  - `rs:tasks/scope_rules.rs` and `rs:tasks/rules/lifecycle.rs`.
  - Plan inheritance is `rs:tasks/rules/plan_inheritance.rs`, read over the whole board by `rs:mindmap/rules/plans.rs` and held on writes by `rs:mindmap/plan_guard.rs`.
  - The board sends what each node inherits (`rs:mindmap/rules/facts.rs`); the frontend reads it, and `ts:utils/plan-scope.ts` walks the Plan View's scopes.
  - [ADR 0001](adr/0001-time-scope-model.md) covers the time-scope model.
- **Spec:** [Time Scopes](spec/time-scopes.md), [§ Plan inheritance](spec/time-scopes.md#plan-inheritance).

### Timing
- **Is:** Pending before the window, Active in it, Lapsed after it. It reads the effective window, own or inherited.
- **Why:** Start should offer only what is in scope now.
- **Without:** next month's work and last month's both crowd today.
- **Lives:** `rs:tasks/rules/lifecycle.rs`; the frontend reads the backend's value (`isStartableWindow` in `ts:utils/filter-tree.ts`).
- **Spec:** [Time Scopes § On-exit behavior](spec/time-scopes.md#on-exit-behavior-timing-resolution-archival-and-the-overdue-flag).

### Due and Overdue
- **Is:**
  - **Due:** the window whose end makes work late. An explicit due wins. A backlogged Task has none. Otherwise, under Keep Overdue, it is the effective window.
  - **Overdue:** a flag set when the work is unfinished, not archived and past the due's end. It shows as an amber border.
- **Why:** being late is separate from being relevant, and late work stays live.
- **Without:** lateness had to be a resolution, which settled and hid work that was still open.
- **Lives:** `rs:tasks/rules/lifecycle.rs` (`effective_due`, `derive_overdue`), and `ts:utils/overdue.ts` on the frontend.
- **Spec:** [Time Scopes § Due scope and the Overdue flag](spec/time-scopes.md#due-scope-and-the-overdue-flag).

### Habit clocks
- **Is:** two clocks:
  - **Window:** lays iterations side by side, and a missed one is Archived, carried into the next one (Overdue), or left Owed.
  - **Interval:** keeps one open instance and counts the Gap from completion.
- **Why:** habits fail differently: a missed run is gone, a missed bill is still owed.
- **Without:** one rule that is wrong for half the habits.
- **Lives:** `rs:flows/rules/habits.rs` and `rs:flows/occurrences.rs`, reading `flow_recurrences.clock` and `miss_policy` (migration 0087).
- **Spec:** [Habits § Clocks](spec/habits.md#clocks).

### Cooldown and done times
- **Is:** a cooldown is a derived block on the next iteration for N finer units after one is done. Under Owed it blocks every open iteration. Every finish records when it happened:
  - `tasks.done_at`;
  - an overlay's `resolved_at`;
  - `achieved_at`, `released_at` and `verdict_at`, from migration 0089.
  
  A Task's done date can be corrected in Advanced.
- **Why:** done on Saturday shouldn't count again on Sunday, and a habit ticked late should count from when it was really done.
- **Without:** back-to-back completions across a window edge, and clocks counting from the moment you remembered to tick.
- **Lives:** `rs:flows/rules/cooldown.rs` (`holds`), `rs:flows/done_date.rs`, `rs:tasks/done_date.rs`; on the frontend, `ts:utils/cooldown-until.ts` and `ts:utils/done-date.ts`.
- **Spec:** [Habits § Cooldown](spec/habits.md#cooldown), [Resources § Done date](spec/resources.md).

## 4. Lifecycle

### Resolution
- **Is:** how a passed window settled an item: Completed, or Missed under Archive. A Habit iteration resolves when every occurrence its template made is settled: done, a compound one by its derived status, a Commitment item's by a verdict (Kept or Broken), a wait item's by its release. A settled item's instant counts for cooldowns and an Interval's gap.
- **Why:** a passed window needs an answer, and the clocks count from it.
- **Without:** old work hangs on with no verdict, and clocks have nothing to count from.
- **Lives:** `rs:tasks/rules/lifecycle.rs` and `rs:flows/occurrences.rs` (`resolutions`, `done_instants`).
- **Spec:** [Time Scopes § On-exit behavior](spec/time-scopes.md), [Habits](spec/habits.md).

### Archival and Backlog
- **Is:** Live, Backlog, Frozen or Archived.
  - **Set by hand:** a Goal or Project's status, a Domain's archive; a Task's stored Archival — Live, Backlog or Archived, one value at a time; a Commitment's or a wait's own archive.
  - **Inherited:** everything beneath a Task or Commitment archived by hand, or an archived Project or Domain, reads as Archived, except a Task In Progress or Doing and what lies beneath it. Nothing below is written, so unarchiving brings the subtree back as it was.
  - **Derived:** a settled window archives, and so does a released wait whose window has passed (or that has none).
  
  A Task is never both backlogged and planned. Delegation is not archival: a delegated Task answers to its own Delegated pill.
- **Why:** "set aside" and "finished" are different questions, and a backlogged Task keeps its real status. Putting a whole branch away should be one write, and taking it back should restore it exactly.
- **Without:** statuses multiply, every filter has to know them all, and archiving a project means archiving every step in it by hand.
- **Lives:** `rs:tasks/rules/lifecycle.rs`, the inheritance in `rs:tasks/rules/archival.rs`, and `rs:filters/facts.rs`, with the Backlog invariant in `rs:tasks/mod.rs`. Migration 0093 stores the Task's and Commitment's hand archive. The gestures: the context menus (`ts:hooks/use-hand-archive.ts`), the editors' Archived switch, and the MCP's `arlesh_tasks.archive` / `unarchive`.
- **Spec:** [Time Scopes](spec/time-scopes.md), [Resources § Archive](spec/resources.md#archive), [Filtering Logic § The Delegated pill](spec/filtering-logic.md#delegated-pill).

### Commitment verdicts
- **Is:** a Commitment is judged, not done: Kept, Broken or Unresolved. Its Verdict Window bounds how long the answer stays owed; past it, the Commitment Expires.
- **Why:** a rule is kept or broken, and an unanswered night may well have been kept.
- **Without:** a missed check-in would count as a broken commitment.
- **Lives:** `rs:tasks/commitments.rs`; whether one has expired is a board fact (`rs:mindmap/rules/facts.rs`), which `ts:utils/commitment-glyph.ts` draws. [ADR 0005](adr/0005-commitment-node-kind.md) covers the Commitment kind.
- **Spec:** [Resources § Commitments](spec/resources.md#commitments).

## 5. Inheritance

### Agentic
- **Is:** a three-state flag (NULL, true, false) that inherits downward and can be overridden. It decides a Task's status model and what the MCP may write. Each Agentic Task has its own brief, and needs a Spec before it can start.
- **Why:** mark a project for agents in one edit, and pull one Task back out of it.
- **Without:** flagging every Task by hand, and agents writing into your own work.
- **Lives:** `rs:tasks/agentic.rs` and `rs:tasks/rules/agentic.rs`; the board sends what each node inherits (`rs:mindmap/rules/facts.rs`), and `ts:utils/agentic.ts` reads it with the node's own flag. The brief is in `task_agentic_briefs`; MCP write access is in `rs:access/`.
- **Spec:** [Resources § Tasks (Agentic)](spec/resources.md), [Link Inheritance](spec/link-inheritance.md).

### Scope containment
- **Is:** four containment rules: `child.TimeScope ⊆ parent.TimeScope`, `Plan ⊆ TimeScope`, `child.Plan ⊆ parent.Plan` and `Due ⊆ TimeScope`. They are checked on every write. Narrowing a parent offers to clamp its descendants. For Plans, a child's own Plan sits inside the Plan it inherits and no Task may be left with an empty one. After a write the board is read once, and a rule broken within the write's reach (what it wrote and everything beneath) is refused, naming the Tasks. A Habit's span sits inside its target's Time Scope and Plan.
- **Why:** a step can't matter outside the window of the thing it is a step of.
- **Without:** children outlive their parents, and plans are scheduled after the work stopped mattering.
- **Lives:** `rs:tasks/scope_rules.rs`, and for Plans `rs:mindmap/plan_guard.rs` over `rs:tasks/rules/plan_inheritance.rs`.
- **Spec:** [Time Scopes § Containment invariants](spec/time-scopes.md#containment-invariants).

### Link inheritance
- **Is:** Time Scope, Plan and Agentic inherit today. Asynchronous deliberately does not. Tags, knowledge-base links and delegation are specified to inherit but not built.
- **Why:** context belongs on the branch.
- **Without:** re-tagging every child, or filters that miss half a project.
- **Lives:** computed on read by ancestor traversal (`rs:tasks/ancestry.rs`).
- **Spec:** [Link Inheritance](spec/link-inheritance.md).

### Privacy
- **Is:** a node's own Private flag. It hides the node and everything beneath it outside Private Mode, and hides it from the MCP even inside a root.
- **Why:** one switch keeps an area out of sight and out of agents' context.
- **Without:** hiding a subtree node by node, and leaking what was missed.
- **Lives:** `rs:access/`; the board sends which root each node is seen through (`rs:mindmap/rules/facts.rs`); the frontend's filter pass hides private nodes.
- **Spec:** [Filtering Logic](spec/filtering-logic.md), [MCP § Access](spec/mcp-server.md#access).

## 6. Blocks

### Block reasons
- **Is:** an ordered list of reasons written on a Task or Goal by hand.
- **Why:** some obstacles are not on the board.
- **Without:** blocked work looks startable.
- **Lives:** `rs:block_reasons/` (table `block_reasons`).
- **Spec:** [Resources § Tasks (Blockers)](spec/resources.md).

### Dependencies
- **Is:** a Task can depend on a Task, a Goal or a stored Expectation. Until the dependency is met, the Task carries the reason "Blocked by {kind} {short id} ({title})". Cycles are refused.
- **Why:** order between pieces of work is a fact worth recording once.
- **Without:** you remember the order yourself, and Start offers work out of turn.
- **Lives:** `rs:tasks/mod.rs` (`add_task_dependency`), `rs:tasks/rules/dependencies.rs` (`dependency_name`), what a Task may depend on (`candidates`, asked by the `dependency_candidates` command), and the board's `dependency_blocks` and `met` facts (`rs:mindmap/rules/facts.rs`); `ts:utils/blocked-by.ts` words them and `ts:utils/dependency-candidates.ts` finds the offered targets in the search.
- **Spec:** [Resources § Tasks (Dependencies)](spec/resources.md).

### Derived blocks
- **Is:** blocks no one writes:
  - an Agent at capacity, on the Agentic Tasks not yet Done of its Claim;
  - a Habit's cooldown;
  - a compound Task whose open sub-items are all blocked.
  
  They gate starting work and never change a status.
- **Why:** one mechanism, so filters, badges and the MCP need nothing new for each.
- **Without:** a special filter rule per feature, each one missing a view.
- **Lives:** `rs:capacity/rules/blocks.rs` (capacity itself is derived from the agents' locks and usage reports), `rs:flows/rules/cooldown.rs` and `rs:tasks/compound.rs`.
- **Spec:** [MCP § Agent capacity](spec/mcp-server.md#agent-capacity), [Habits § Cooldown](spec/habits.md#cooldown), [Filtering Logic](spec/filtering-logic.md).

## 7. Reading it out

### Presets
- **Is:** All, Plan, Start, Do, Backlog and Unblock, each a rule over derived facts. Start, for example, drops:
  - blocked subtrees;
  - Pending and Lapsed work, but not Overdue work;
  - work whose Plan is still ahead;
  - On Agent work, unless asked for.
- **Why:** "what can I begin now?" should have one answer everywhere.
- **Without:** each view invents its own idea of "now".
- **Lives:** `rs:filters/` (`facts.rs`, `rules.rs`, `tree.rs`, `list.rs`), and `ts:utils/filter-tree.ts` and `ts:utils/list-filter.ts` on the frontend.
- **Spec:** [Filtering Logic](spec/filtering-logic.md), [Mindmap § status preset](spec/mindmap-view.md).

### The conformance pair
- **Is:** every rule the frontend must answer per render or per pointer move has one definition, in a Rust `rules` module, and reaches the frontend one of two ways: a TypeScript copy pinned by a shared case file under `conformance/`, run against both ends ([ADR 0010](adr/0010-business-rules-layer.md)), or — for the rules the optimistic lane predicts a write with — the Rust rule itself, compiled to wasm from the `arlesh-rules` crate (`arlesh-rules-wasm`, `src/wasm/rules.ts`; [ADR 0012](adr/0012-optimistic-own-field-rendering.md) decision 13), with the same corpus replayed through the wasm. The wasm-backed rules are the status step, `Alt+Enter`, the Compound refusal and the verdict (`task-gestures.json`), the parenting table (`parenting.json`), and the Plan View's triage, refusal and take-out (`plan-triage.json`). The pinned TypeScript copies are the presets, the Archived, Backlog and Delegated pills and the List View's pills (`preset-filters.json`), the list sections (`list-sections.json`), the Zen View's contents and locked presets (`zen-contents.json`), the status models' conversion (`task-status.json`), the Habit fold (`habit-fold.json`), the cooldown options (`cooldown.json`), the cycle grid (`flow-cycles.json`), the Plan View's sections (`plan-triage.json`), and scope keys, windows, labels and the day boundary (`scope-keys.json`).
- **Why:** the views filter and draw on every keystroke without a round trip, and the corpora keep the copies honest; everything else the frontend reads from the backend instead.
- **Without:** the agent's board and yours drift apart silently.
- **Lives:** `conformance/`, run by the `*-conformance.test.ts` files beside each TypeScript copy or wasm call and by the Rust tests under `src-tauri/tests/`; the wasm lives in `crates/arlesh-rules`, `crates/arlesh-rules-wasm` and `src/wasm/`.
- **Spec:** [Filtering Logic § Where the definition lives](spec/filtering-logic.md).

### Pills and the focus exemption
- **Is:** filters combine as Any, All and Not. The selected node stays on screen, dimmed, after your own edit stops it matching.
- **Why:** completing a Task under Plan shouldn't make it vanish from under the cursor.
- **Without:** every edit risks losing your place.
- **Lives:** `rs:filters/pills.rs` (the pills, also on an MCP read), `ts:utils/list-filter.ts`, `ts:utils/filter-modes.ts`, `ts:utils/focus-exemption.ts` and `ts:utils/filter-layout.ts`.
- **Spec:** [Filtering Logic](spec/filtering-logic.md).

### Views
- **Is:** five views over one tree and one filter model:
  - **Mindmap:** the tree;
  - **List:** rows;
  - **Plan:** triage into scopes;
  - **Steps:** one level at a time;
  - **Zen:** what is in progress.
- **Why:** different jobs need different shapes of the same truth.
- **Without:** five boards to keep in step.
- **Lives:** `ts:components/MindmapView`, `ListView`, `PlanView`, `StepsView` and `ZenView`, with tabs in `ts:stores/`.
- **Spec:** [Tabs](spec/tabs.md), [Mindmap](spec/mindmap-view.md), [List](spec/list-view.md), [Plan](spec/plan-view.md), [Steps](spec/steps-view.md), [Zen](spec/zen-view.md).

### The MCP
- **Is:** the agents' door to the board.
  - Agents see only inside the roots you open, and never anything private.
  - They write only Agentic Tasks, and create Tasks Agentic.
  - They read the same derived board you see, paged.
  - They hand work back by asking a question or raising a review.
- **Why:** a clean, bounded context for an agent, on the same truth you see.
- **Without:** agents read everything, or a separate copy that disagrees.
- **Lives:**
  - `rs:mcp/` (snapshot, tasks, waits, agents, `ids.rs`, `access.rs`, `capacity`) and `rs:access/` (`AccessMap`).
  - The roots are stored in `mcp_roots`.
- **Spec:** [MCP Server](spec/mcp-server.md).

### Agents and Claims
- **Is:** the identity behind an MCP session.
  - A session starts unattached and sees nothing; a one-time PIN (or its agent token) makes it an **Agent**, bound for the connection.
  - An Agent holds at most one **Claim**: a subtree inside your roots that is its whole view. One active Claim per node; a paused Claim frees the subtree and reads only.
  - Agents declare an **Account**; usage is kept per account, and an Agent is at capacity while a window of its account is full before its reset. Derived, so it lifts by itself.
  - A subagent is a **Child Agent** under the session's Agent, told apart by a **Sub-token** on each call. Its **Sub-Claim** lies inside the parent's Claim and is no overlap with it; the parent's Claim is the child's roots. Its standing and capacity are derived from the parent's; it goes when its parent goes, its Task is set Done, or its subagent stops holding nothing open (no Task still On Agent, no open wait).
- **Why:** several agents can work one board without overlapping, each in a bounded context, and one agent hitting its plan limit blocks only its own work. Child Agents give each subagent its own Task as its view and show it in Settings.
- **Without:** every session sees the same roots, two agents write one subtree, and a limit hit by one blocks everyone or no one; a subagent sees and writes its orchestrator's whole Claim and shows nowhere.
- **Lives:** `rs:agents/` (`rules/claims.rs` for claims, sub-Claims and standing, `rules/` for usage and PINs; `service.rs`), `rs:mcp/agents.rs`, `session.rs` and the `sub_token` door in `rs:mcp/mod.rs::call_tool`, the `agents` tables (migrations 0101, 0102 journaled, 0105 `parent_id` and the removal triggers, 0106), and `plugins/arlesh/` for registering, pausing and resuming children.
- **Spec:** [Agents](spec/agents.md), [ADR 0018](adr/0018-agents-claims-and-account-capacity.md), [ADR 0019](adr/0019-child-agents-and-sub-claims.md).

### The server
- **Is:** `arlesh-server`, the board over HTTP. It is the first step toward multi-device, where the app becomes a client of it.
  - It runs the core through the Python bindings, and adds no rules of its own.
  - Every request carries a bearer token, and the token names the client the journal records.
  - It serves the MCP too, at `/mcp`, behind its own low-privilege connect token (device tokens do not work there).
  - It holds the database while it runs, as the app does, so there is one writer per database: it will not start while the app or another server holds it, unless forced.
- **Why:** one copy of the board, reachable from more than one device, with one writer.
- **Without:** the board lives only inside the running app on one machine.
- **Lives:** `crates/arlesh-py/python/arlesh/server/` (the `arlesh[server]` extra and the `arlesh-server` command).
- **Spec:** [HTTP Server](spec/http-api.md).

### Client mode
- **Is:** each device runs **Standalone** (its own database file, as the app always has) or as a **Client** of `arlesh-server`.
  - Every Tauri command goes through one **Backend port**: `SqliteBackend` in-process, or `HttpBackend` calling the server's routes, one route per method.
  - The server's change stream (`/events/changes`) reloads every device's windows as a local write would.
  - Undo is per device: each device's token is its own client.
  - With the server unreachable, the last board stays on screen, read-only; nothing is queued.
  - People and the knowledge base stay Standalone-only.
- **Why:** one board shared by several devices, with the app above the port unchanged.
- **Without:** a second app for the server, or every component taught about HTTP; devices that each hold a different board.
- **Lives:** `crates/arlesh-backend/` (`sqlite/`, `http/`), `src-tauri/src/client_mode/`, `conformance/client-mode.json`; ADR 0011.
- **Spec:** [Client Mode](spec/client-mode.md).

### Pending writes
- **Is:** an action the board shows before the server has answered it: a status step, `Alt+Enter`, a verdict, a wait release, a rename, an editor's Save, or a new child or sibling.
  - Its **patch** sets only the node's own fields. Nothing derived is patched; derived values follow the answer's reload.
  - The window's pending writes are one **lane**, sent one at a time in order. Every other write waits for the lane to empty.
  - A pending node pulses faintly (a dotted outline under reduced motion) until the server answers.
  - The server wins: each fresh board is drawn with the unanswered patches over it, and a patch is dropped once a board that reflects its write is on screen.
  - A refusal rolls back that patch and every later one on the same node, with one toast. An unreachable server rolls back the lane.
  - A new node is a placeholder with a temporary id, and writes queued on it are rewritten to the real id before they are sent.
  - `Ctrl+Z` cancels a still-queued action locally, and otherwise waits for the lane and undoes on the server.
- **Why:** in Client mode every write is a round trip plus a whole-board reload, and a press that shows nothing for that long feels broken.
- **Without:** every press waits on the network. Or, with patches drawn some other way, a board that computes derived values the server never agreed to, or flashes the old value between the answer and the reload.
- **Lives:**
  - `ts:utils/pending-writes.ts` (the lane's reducer), `ts:utils/apply-pending-writes.ts` (the patch over the built tree), `ts:stores/use-pending-writes-store.ts` (the lane and its sender), `ts:hooks/use-pending-write.ts`.
  - `ts:components/MindmapView/use-mindmap-data.ts` returns the patched tree.
  - [ADR 0012](adr/0012-optimistic-own-field-rendering.md) covers it; it reverses ADR 0010's answer 2 for these actions only.
- **Spec:** [Client Mode](spec/client-mode.md), *Pending writes*; [Undo](spec/undo.md), *Undo with writes pending*.

## 8. Keeping it honest

### The undo journal
- **Is:** SQL triggers on every journaled table record each row's before and after image. One gesture is one step, and Ctrl+Z replays it in reverse, across windows. MCP writes are journaled as the agent's, and another client's writes as that client's; neither is undoable from the app.
- `answer_drafts` is journaled, and one `Ctrl+Z` undoes a whole sent batch: the drafts come back and the waits read Review again.
- **Why:** a trigger can't be forgotten by a command that doesn't know it exists.
- **Without:** an inverse to write for every one of eighty-odd commands, with the next one missing it.
- **Lives:**
  - `rs:undo/`, and `scripts/generate-undo-triggers.sh`, which a test compares against the schema.
  - [ADR 0006](adr/0006-undo-via-a-trigger-written-row-journal.md) covers the trigger-written journal.
- **Spec:** [Undo](spec/undo.md).

### Clients and a second writer
- **Is:** every write is journaled with the client it came through: the desktop app is `desktop`, and anything else that opens the database to write (a Python session through the bindings) names itself.
  - The client is a second axis beside the source: source is who acted (you or an agent), client is which program carried it. An MCP write is source `mcp` from client `desktop`.
  - The app's Ctrl+Z takes only `user` entries from `desktop`.
  - The app holds the database while it runs (a lock file beside it). Another writer is refused unless it forces; reading is never refused.
  - A write-open migrates; a read-only open never does, and refuses a schema that is behind. A schema newer than the build is refused either way.
- **Why:** more than one program writes the board now, and each must be able to tell its own changes from another's.
- **Without:** Ctrl+Z in the app would reverse what a script did, and a script could rewrite rows under the app's open windows without anyone being warned.
- **Lives:**
  - `rs:database/client.rs`, `rs:database/hold.rs`, `rs:database/open.rs` and `rs:database/rules.rs`; `SessionFactory::begin` stamps the client.
  - Migration 0092 adds the column and the stamping trigger; `rs:undo/` filters the stack by client.
  - `crates/arlesh-py/` is the Python host.
- **Spec:** [Undo](spec/undo.md), *Clients, and a second writer*.

### Migrations
- **Is:** numbered schema steps, applied in order and never edited once applied. Data is moved aside, never dropped; for example, `retired_beads_ids` from 0091.
- **Why:** your real database must reach every new shape without losing anything.
- **Without:** upgrades that refuse to start, or quietly discard history.
- **Lives:** `crates/arlesh-core/migrations/`, run by sqlx at startup (`rs:database/`).
- **Spec:** the migration notes in each area file.

### A truthful board
- **Is:** three habits keep the board true:
  - Nothing derived is stored, so nothing derived goes stale.
  - A pending write shows only its own node's own fields, and only until a board that reflects it arrives.
  - Every window hears about every change.
  - An agent whose next step is yours must say so with a question.
- **Why:** you act on what the board says, and a board that lies costs more than none.
- **Without:** stale copies, windows that disagree, and work that looks held when it is waiting on you.
- **Lives:** `rs:board.rs` and `ts:api/board.ts` for the board-changed broadcast, and `AGENTS.md` for the hand-back rule.
- **Spec:** [Windows & Tray § The board-changed broadcast](spec/window-tray.md#the-board-changed-broadcast), [MCP § Agentic waits](spec/mcp-server.md#agentic-waits).

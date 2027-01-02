# Arlesh — Domain Glossary

Canonical terms used throughout Arlesh. Code, translation keys, and documentation must use these names consistently.

---

## Entities

**Aspect** — One of six built-in, color-coded top-level life-area containers (Body, Connections, Growth, Duty, Flow, Self). Fixed roots of the domain tree; not user-managed.

**Project** — A large organizational domain (hobby, habit, workplace, etc.) parented under an Aspect or another Project. May link to an Obsidian knowledge-base directory.

**Domain** — A general-purpose organizational container. Can parent Goals, Tasks, Tags, or other Domains.

**Tag** — A flat leaf node used as a resource marker. Each Tag belongs to a Domain parent. Tags cannot parent other Tags.

**Goal** — A desired state. Parented under a Project, Domain, or another Goal. Can have sub-goals.

**Task** — An action item. Parented under a Project, Domain, Goal, Commitment, or another Task. Can depend on Tasks, Goals and Expectations. A delegated Task has every effect of archival.

**Info** — A free-standing note: a one-line body plus an optional long-form **Details** text, stored in `infos`. Parented under an Aspect, Project, Domain, Tag, Goal, Task or another Info (a Tag holds nothing else). Carries no status, scope or tags; on the Mindmap an Info rides along with a kept node but never keeps one.

**Flow** — A template for a Goal/Task subtree, materialized on demand. A new node kind. Has a title, an **Instance Type** (goal or task), an optional **Target Node**, and a **Flow Window**. May be parented under an Aspect, Domain, Project, or Goal.

**Flow Window** — A Flow's own relevance window, resolved against the start anchor at materialization. Two forms: a **Span** — a coarse Duration of N of a scope kind (`day`/`week`/`month`/`season`), a relative *length* — or a **Phase** — a sub-day, fixed *time-of-day*: a part-of-day band (e.g. Evening) or an exact `HH:MM–HH:MM` clock range, carried date-free on the template and combined with the anchor's date on start. A Habit whose window is a Phase recurs at that fixed time-of-day, stepping whole days by its Gap ("10:00–12:00 daily", "Evening every 2 days").

**Instance Type** — Whether a Flow materializes its root (and constrains its children) as a Goal, a Task, or a Commitment.

**Target Node** — The node under which a Flow's instances are created. **Optional: unset means "my parent"**, resolved wherever the target is read rather than stored on the Flow — so moving a Flow moves its instances with it, and a stored Target Node is by definition a deliberate override that a move leaves where it was put. Overridable again when starting the Flow.

**Flow instance** — The result of starting a plain (non-habit) Flow: a real, persistent, independent Goal/Task subtree copied under the target. Retains a stored link to its originating Flow used only as a UI indicator (no cascading edits). Habit instances differ — they are virtual (see Habit). Dependencies declared between flow items are **remapped per instance/iteration** (Implement waits on this instance's Specify, not the template's); cross-iteration dependencies are not auto-created.

**Flow item** — A child of a Flow (a flow task or flow goal). Like a normal Task/Goal but additionally carries one or more **Cycle Scope** / **Cycle Plan** pairs (see those terms).

**Cycle Scope** — A flow item's *relative* relevance window, expressed as the Nth subscope of the flow scope (a scope kind lower than the flow's), e.g. "3rd day of the 2-week flow scope." Null means the whole flow scope. Resolved to a concrete Time Scope when the flow is started.

**Cycle Plan** — A flow item's *relative* Plan within its Cycle Scope (e.g. the morning of that day). It may also be the Cycle Scope itself — what a cycle pair's **Planned** toggle sets, for a scope of any kind, and for a whole-scope pair the whole flow window; with no Cycle Plan an occurrence is unplanned. Resolved to a concrete Plan on flow start. A flow item may hold multiple (Cycle Scope, Cycle Plan) pairs; each pair materializes a separate item per start/iteration.

**Habit** — A Flow with a Recurrence pattern. Its instances are generated automatically per iteration and are **virtual**: each is identified by (flow item, iteration scope), rendered from the template, with only divergences (status, edits, dependencies, deletion/archival tombstones) persisted as **Modification** rows. A Habit is **Archived** by the editor's *Archive & new*: it stops recurring, and existing occurrences survive.

**Recurrence** — A Habit's pattern, composed of **Repetition** (a Start anchor, an optional Gap of N of a scope kind, and an optional end) and a **Clock** (see below).

**Clock** — What decides when a Habit's next occurrence falls. **Window**: iterations tile from the Start, one per Flow Window plus the Gap, and a **Miss policy** says what becomes of one that passes unfinished — `archive` (it lapses, Missed and archived; never Overdue), `owed` (it stays open, due at its own window, beside the later ones) or `overdue` (it is archived as Missed, and the iteration open now carries it, due at the first missed window: "W3 from W1"). **Interval**: one open instance; the next one's window starts the unit after the one the last was completed in, plus the Gap; its flow may be Unscoped. Stored as `clock` `window`/`interval` and `miss_policy` `archive`/`overdue`/`owed`. *Avoid*: Consumption, Destructive, Accumulating, Overlapping, Blocking, catch-up (the model before 2026-10-01).

**Iteration** — One concrete occurrence window of a Habit, anchored from the Repetition Start plus accumulated flow-scope-and-gap steps. For a **Span** window each iteration occupies one flow window and the Gap is the idle span between one window's end and the next's start, snapped to the canonical scope. For a **Phase** window each iteration is the fixed band/time on its anchor day and the Gap is the whole-day stride between occurrence days (the time-of-day stays fixed) — e.g. "Evening every 2 days". Identified by its anchor scope.

**Modification** — A persisted divergence of a virtual Habit instance from what the template would render, keyed by (flow item, iteration scope). Carries an overridden status, title or blocked reason; a **tombstone** (deleted by the user, lapsed when its iteration passed unfinished, or missed); and per-iteration dependency edges added or suppressed. An instance with no Modification renders purely from the template.

**Commitment** — Something that must be *kept* rather than *done*: an obligation or abstention holding over a window ("asleep by 23:00", "no social media today"). A content node kind alongside Goal and Task, parented anywhere a Task can be, and able to parent Tasks and other Commitments. Unlike a Task it is never completed by acting; it carries a **Verdict** instead of a status, and it is never scheduled, delegated, blocked or depended upon. Recurs by being a Habit's **Instance Type**.

**Expectation** — A wait: something outside your own action that you are waiting on to be released, and may want to monitor (a training run finishing, someone replying). A content node kind parented anywhere a Task can be, holding only Info notes. **Pending** until **Released**, and separately archivable. Tasks can depend on one, and a pending one blocks them; it depends on nothing. Carries a Time Scope and tags like a Task, but no Plan, and an optional **Check every** (a count of days, weeks, months or seasons, from a **Starting** day): while a check is due, a virtual *check task* hangs beneath it, and completing it sets the next one interval after. A **stored** Expectation is created with `Shift+E`; a **spawned** one is the virtual wait derived from an **Asynchronous** Task's template while the Task is done — nothing stores it but an overlay of its own state (released, archived, last check), keyed by the Task and ignored while the wait is not derived. A delegated Task carries a virtual Expectation of its own, released when the Task is done. Not an action item: it is released, never done.

**Verdict** — A Commitment's resolution: `unresolved` · `kept` · `broken`. Always recorded explicitly — neither outcome is ever inferred, from the passage of the window or from the state of the Commitment's children. `unresolved` is the initial value and means only "you have not said".

**Verdict Window** — How long past the end of a Commitment's Time Scope a Verdict may still be recorded. While it lasts the Commitment stays live; once it passes an `unresolved` Commitment is Archived, still unresolved. Expressed as a **Duration** — a count of N of any scope kind — in the same form a Habit's **Gap** and a Time Scope's Duration take, and independent of the Commitment's own scope kind: a monthly commitment may be answerable for two days. Set per Commitment and inherited down the tree like Time Scope; there is no global default. A **commitment Habit** carries one on the flow itself (`flows.verdict_window_n/kind`) and every one of its iterations resolves to that: a virtual iteration has no `commitments` row to carry one, and the flow's Target Node is normally a Project or Domain, which carries none either.

**Backlog** — A Task deliberately set aside: not in play now, kept for later. A stored **Archival** value on Tasks (`Archival::Backlog`), independent of the Task's status, which continues to say where the work stands. Hidden from the Plan and Start presets together with its whole subtree, shown under All, and browsable on its own via the **Backlog** preset. The Task-side counterpart of a Goal's or Project's **Frozen**, but a separate state: neither maps to the other. A Task cannot be both backlogged and planned.

**Agentic** — A Task marked as work that suits being handed to an agent. A stored three-state flag on Tasks (`tasks.agentic`: NULL = inherit, true, false) that **inherits downward and is overridable**, the rule specced for Delegation (not built for Delegation yet — see *Not built yet*): a Task with no value of its own reads its nearest flagged ancestor, and an explicit value — agentic *or* not agentic — replaces it for that Task and its subtree. Inherits *through* kinds that carry no flag (Goal, Project, Domain), and is read only on Tasks. Independent of **Delegation**: the flag says the work suits an agent, a delegate says who holds it, so a Task may be both. Set from the Task editor's Agentic control beside Asynchronous, badged in both views, and filterable as its own List View pill dimension. While a Task reads as Agentic it carries an **Agentic brief**, and its status is the **Agentic status** model rather than the ordinary **Task status**: a change of kind (a flag change, or a move under another ancestor) converts it explicitly, and is refused, naming the Tasks, where a status has no counterpart. Nothing about it dispatches anything.

**Delegate** — Who holds a delegated Task: a **Person**. Stored as a `(kind, id)` pair on Tasks (`tasks.delegate_kind` / `delegate_id`). The **Agent** delegate was removed on 2026-10-01: delegation hands over responsibility, which an agent cannot hold, so an agent holds a Task as **On Agent** (see *Agentic status*) instead. Specced to inherit downward and be overridable (not built yet — see *Not built yet*). Independent of **Agentic**. Nothing about it dispatches anything.

**Agentic brief** — What an agent reads about an Agentic Task in place of an issue tracker's entry: a **Priority** (MW, A, B or C, most urgent first), **Spec**, **Design**, **Acceptance criteria** and **Notes**. The Task's own — it never inherits, where the flag does — and kept whatever the flag says (`task_agentic_briefs`). A Task that reads as Agentic cannot be started — claimed into On Agent, or taken into Doing — without a Spec: the move is refused out loud.

**Agentic wait** — An Expectation an agent raised on the Agentic Task it is working: "the agent is waiting on you", the replacement for `bd human`. A boolean, an optional **note**, a **question** flag and an **answer** on the Expectation. A **question wait** (the default) asks the user: the note carries the question, and it is released only with an answer, by the user in the app or by the agent recording one it got itself. A **review** is its own kind of agentic wait (see **Review**). A wait that is **not a question** waits on something non-human, like CI, and is released with no answer, typically by the agent. Only a direct child of a Task that reads as Agentic can be one. **The app does not draw an agentic wait**: it stays an Expectation for agents through the MCP, and the Task it hangs under shows the open question or review and is where it is answered. A wait the user made by hand is drawn as ever.

**Review** — An agentic wait with which an agent hands finished work back for a verdict. Carries a title, a summary of what changed, optional **links** (each a label and a URL: a PR, a doc, a build; Arlesh stores them and never follows them) and **hand tests**, a read-only list of what the user can try by hand. The user answers with a **verdict** stored as a value, `approved` or `changes_requested`, plus one free-text note; **Approve** is the user's explicit word to merge the PR when there is a PR link. Either verdict releases the review and the Task reads On Agent: the agent merges and sets Done after `approved`, or fixes and raises a new review after `changes_requested`. Not to be confused with the **Review** status, which a Task reads while any question or review of this kind is open.

**Asynchronous** — A Task whose doing starts a **wait** rather than finishing something: send the email, order the part, kick off the build. A stored boolean on Tasks (`tasks.asynchronous`, NOT NULL, default false) that **does not inherit** — deliberately unlike **Agentic** — because "starts a wait" is a property of one concrete action, and a subtask of an asynchronous Task is usually the work you do *after* the wait. Tasks only. While the flag is on the Task may carry an optional **Expectation template** (title, tags, a Time Scope rule, Check every; no status); while such a Task is done, a virtual **spawned** Expectation is derived from it. Without a template nothing is spawned. Set from a switch in the Task editor (the template fills the Expectation section below it) and the bare `W` key, badged in both views with an hourglass, filterable as its own List View pill dimension, and the flag the List View's opt-in **Asynchronous first** ordering reads.

**Compound** — A Task set to **consist of its sub-items**: its status is derived from its whole subtree and never set by hand. A stored boolean on Tasks (`tasks.compound`, NOT NULL, default false) that does not inherit; stored Tasks only. Every Task (Habit occurrences and check tasks included), Goal, wait and Commitment beneath it counts unless it is effectively Archived; a Goal counts Done when Achieved, a pending wait or an Unresolved Commitment counts Started. The **progress rule**: all Done → Done; else any In Progress → In Progress; else any Started or Done → Started; else To Do. Derived on every board load, never stored; manual status writes are refused. When every open item beneath it is blocked, it is blocked too (a derived block reason). Set from a switch in the Task editor and the bare `V` key, offered on every Task that takes it (its switch reads *Extends beyond its children* off and *Consists purely of its child tasks* on). The Task editor greys out the statuses a Task cannot hold — anything on a Compound Task, below the floor its sub-items derive, Done over open ones; its status glyph's outer ring is dashed. Switching it off keeps the derived status as the stored one. Compound means the sub-items are **exhaustive**: Done is derived on completion and a manual In Progress is refused. When it reads as Agentic it shows On Agent, or Review, as its items say (Doing or In Progress beats both; Done items are ignored). Any **other** Task with sub-items reads at least Started or In Progress by the same counting, its own stored status raised and never lowered, and cannot be set Done while a counted item is not Done; Agentic status is not derived from sub-items.

**Instance child** — A real node attached to one virtual Habit instance and no other, keyed by the same (instance, iteration scope) pair a **Modification** is. May be anything a Task can parent. Is not an instance and never gates resolution directly, but an open one blocks marking its occurrence done (refused, as for any Task with an open sub-item), so the occurrence stays open until it is finished or archived; nothing about that is stored. Archives with its occurrence as a unit, and counts as a divergence — so `delete instances and regenerate` removes it.

**Path header** — A List View row's location, rendered once above the contiguous run of rows that share it (`Growth › CODE › ARLESH › Features`). Names every ancestor **not** rendered as a row above the task — always through to the Goal, and including any ancestor Task the active filter hides. Each segment is clickable and **enters** that node as the subtree, the same re-rooting `Ctrl+O` performs. Replaces the former Goal header and its visibility toggle.

**Visible depth** — How far a List View row is indented: the number of its ancestor Tasks that are themselves visible rows under the active filter, not its depth in the tree. The counterpart of the **Path header**, by one rule — the header names every ancestor not rendered above the row, the indentation counts every ancestor that is — so the list never implies a parent that is not on screen.

**Blocker** — A condition that prevents a Task from being acted on. Either an explicit string reason or a virtual block from an unmet dependency.

**Dependency** — A prerequisite relationship from a Task to another Task or Goal. Circular dependencies are rejected at write time.

---

**Gesture** — One thing the user did, and the unit Ctrl+Z reverses. A gesture may span several backend commands: pasting five nodes is five commands and one gesture. Opened and closed explicitly by the caller, and opens **nest and join** — an open inside an open joins the gesture already running rather than starting a second one, so only the outermost close ends it. A gesture that is never opened is simply one command's worth of undo rather than a broken one.

**Undo Journal** — The record of every journaled row change, written by database triggers rather than by the commands themselves, so a command cannot fail to be covered. Each entry carries its gesture, the row before and after, and the **source** of the write.

**Write source** — Who caused a write: the user, or the MCP server. Both are journaled; only the user's enter the Undo Stack.

**Agent** — An AI session that attached to the MCP with a one-time PIN (or its agent token): a name, an **Account** label, a session id and at most one **Claim**. Kept in the database (`agents`), journaled: the user's Settings edits to it and its Claim are undoable, and its own writes are journaled as `mcp` and never enter the Undo Stack. Listed in Settings → Agents, apart from the Devices list. Not a device and not a person. An unattached MCP session is not an Agent: it may call only the attach tool. The MCP session is bound to its Agent; a subagent sharing the connection is told apart as a **Child Agent** by its **Sub-token**, and a call without one runs as the session's Agent. See ADR 0018.

**Child Agent** — A subagent of an attached session, registered as an Agent of its own under the session's Agent (`agents.parent_id`) and listed nested under it in Settings → Agents, named from the subagent's description. It uses its parent's account, so capacity and locks follow the parent; it has no lock of its own and cannot have children. It holds at most one **Sub-Claim**. The arlesh mod registers it when the subagent starts, pauses its Sub-Claim when the subagent stops and resumes it when the subagent is resumed. It is removed when its parent is removed, when the Task its Sub-Claim names is set Done (stored status), in the same Gesture, or when its subagent stops holding nothing open (no Task still On Agent, no open wait under it). See ADR 0019.

**Sub-Claim** — A Child Agent's Claim. It must lie inside its parent's Claim, which plays for the child the part the user's MCP roots play for an Agent; it is not an overlap with the parent's Claim, and the parent keeps its whole Claim, the Sub-Claim included. Overlap and shadowing are judged among one parent's children only. It reads Paused while its own Claim or its parent's is paused, and Unreachable while the parent sees nothing or the Sub-Claim has left the parent's Claim.

**Sub-token** — What a Child Agent's calls carry: the optional `sub_token` argument every MCP tool takes. A call with it runs as that child and sees only its Sub-Claim; without it, as the session's Agent. Answered once by `arlesh_agents.register_child`, kept as a digest, accepted only from the parent's own session. A convention between a session and its subagents, not a security wall, and not an agent token: it cannot attach and the wait stream refuses it.

**Claim** — The subtree an Agent holds, and its whole view: it reads and writes only inside it, as if it were its own MCP root, within the user's MCP roots and with private nodes hidden. **Active**: held; no other active Claim may cover any node of it, ancestors and descendants included. **Paused**: set aside by the agent or by hand so another agent may claim the subtree; the Agent keeps its token and reads the subtree but writes nothing, and resuming is refused while an active Claim overlaps. A Claim lasts until released. Of two Claims that come to overlap (a node was moved), the older keeps its place and the younger is **shadowed**; a Claim whose root is gone or no longer inside the user's roots is **unreachable**. Either sees nothing.

**Account** — The plan whose usage limits a group of Agents share, named by a label the Agent declares (not authenticated against Claude). Usage is kept per account as the last report of each limit window. An Agent is **at capacity** while any window of its account sits at 100% before its reset, or while it or its account is locked by hand; derived from the reports and now, so it lifts at the reset by itself. At capacity, the Agent's claimed Agentic Tasks read blocked. There is no app-wide capacity lock.

**Connect token** — The one low-privilege bearer token of a server (`connect_tokens`, issued with `arlesh-server connect-token`) that admits an MCP session to `/mcp` and lets it call the attach tool, nothing else. Device tokens do not work on `/mcp`.

**PIN (agent)** — A one-time, eight-digit code, valid five minutes, that a signed-in client asks for (Settings → Agents, or the desktop's loopback door) and hands to an agent so it can **attach**. Distinct from the six-digit pairing PIN of a device.

**Attach** — The one thing an unattached MCP session may do: `arlesh_agents.attach` with a PIN (a new Agent) or an agent token (the same Agent again), optionally claiming a subtree. Binds the session to the Agent. The binding lives in memory, so a restarted server asks the agent to attach again with its token.

**MCP root** — A stored node whose subtree the MCP endpoint may see. The MCP reads everything inside a root and nothing outside every root; with no roots it sees nothing. Inside a root an **Agentic** Task is writable too and everything else is read-only; private nodes stay hidden throughout. Stored on the board (`mcp_roots`), journaled, and set on the settings modal's *Agents* page (called *MCP access* until 2026-10-01).

**Undo Stack / Redo Stack** — The gestures Ctrl+Z will reverse and Ctrl+Shift+Z will reapply. One pair for the whole app, not one per tab or window. Session-scoped: closing Arlesh empties both.

**Tab** — One place in the board you are looking at, held open alongside others. A Tab **owns** everything about a view of the board: its **subtree root**, which View it shows (Mindmap, List or Plan), its branch orientation, the scope kind its Plan View pass fills, its Mindmap filter set and its List View filter set, its selection, its collapsed nodes, the Habit histories it has opened and its pan/zoom. Switching Tabs swaps all of it at once, and nothing a Tab owns is visible to, or changed by, another Tab. What is **app-wide** and shared across every Tab: the theme, the **Clipboard**, the Undo/Redo stacks, the display preferences in the settings modal and in the Plan View's two pane menus, and the board itself. A Tab's name, root, view, orientation, Plan scope kind, both filter sets and opened Habit histories are restored on reopening; its selection, collapsed nodes and pan/zoom are not — those are working state.

**Saved Tab** — A named Tab setup kept to reopen: its place, view, filters, branch orientation, Plan scope kind, Steps card size, Zen strips and opened Habit histories. Shared by every device, and not part of the board's undo history. A scope filter in it is either fixed or *the current one*, which means whichever day, week, month or season is current when it is read. Names need not be unique. Distinct from a **restored tab**, which is a Tab the device reopens after a restart.

**Linked tab** — An open Tab that came from, or was saved as, a Saved Tab. It **matches** until its name, place, view or filters differ from what was saved, and has then **changed**. Changing it never changes the Saved Tab; **Update** does. Several Tabs may be linked to one Saved Tab.

**Pinned tab** — A Tab that sits before the others in its window and asks before it closes. A pin belongs to one device and says nothing about whether the Tab is saved.

**Step** — The node you are standing on plus its direct children: one screenful of the **Steps View**. You **descend** into a card and **climb** back out, and the metaphor is a staircase. Deliberately not *level*, which already means a scope level (day → week → month → season) with "level node" as a concrete thing in Habits. A Step's header card is the node itself, drawn so it can be acted on without leaving the level; at the true root it stands for the whole board and has no node behind it.

**Tab label** — What a Tab is called in the strip: the title of the subtree it is rooted at, or a fixed label for a Tab showing the whole tree. Stored with the Tab rather than looked up, since an inactive Tab has no view mounted to resolve a title; refreshed whenever that Tab is visited.

## Status values

**Task archival:** `live` (Live) · `backlog` (Backlog) — Tasks only; a Task is never manually Archived.

**Goal / Project archival:** `live` (Live) · `frozen` (Frozen) · `archived` (Archived) — `backlog` is never valid here.

**Commitment verdict:** `unresolved` (Unresolved) · `kept` (Kept) · `broken` (Broken)

**Task status:** `todo` (To Do) · `in_progress` (In Progress) · `started` (Started — begun and paused, not being done right now) · `done` (Done)

**Agentic status:** `todo` (To Do) · `on_agent` (On Agent — an agent holds it) · `review` (Review — On Agent with the agent's question open; derived, never stored) · `doing` (Doing — the user is on it) · `done` (Done)

**Goal status:** `active` (Active) · `achieved` (Achieved) · `frozen` (Frozen) · `archived` (Archived)

**Project status:** `active` (Active) · `achieved` (Achieved) · `frozen` (Frozen) · `archived` (Archived)

---

## Knowledge Base

**Knowledge Base** — The external Obsidian vault integrated with Arlesh.

**Scope** — A time-range entity (Part of Day / Day / Week / Month / Season, or an Exact window), identified by its value key, a JSON object such as `{"kind":"week","date":"2026-09-20"}`. Scopes are derived, never stored.

**Season** — A three-month period.

**Part of Day** — A sub-day scope: one of Morning, Noon, Afternoon, Evening, Night, Premorning. The smallest *canonical* (calendar-aligned) scope granularity.

**Exact scope** — A scope defined directly by two arbitrary datetimes at minute precision, outside the canonical season/month/week/day/part hierarchy. Always already in datetime-boundary form.

**Time Scope** — An item's *relevance window*: when a Task or Goal is meaningful. Expressed in one of two forms — **Boundaries** (an explicit start and end Scope of the same kind, forming an inclusive range) or **Duration** (a start Scope anchor, defaulting to the current scope, plus a length of N of that kind). Both forms resolve to a concrete inclusive `[start, end]` window. On a standalone item the Duration form is **snapshotted** to a fixed window at save time, while persisting its duration parameters (anchor, N, kind) so views and edits stay duration-shaped; inside a Flow template the Duration/cycle scope stays **relative** and is resolved per-instance against the flow scope. A null Time Scope means **inherit the nearest scoped ancestor's window**; an item is truly **Unscoped** (always relevant) only when no ancestor is scoped. Distinct from a Plan.

**Plan** — The specific Scope a Task is *scheduled into*. Tasks only (Goals have no Plan). Must fall within the task's Time Scope (the same scope or a subscope of it). Replaces the former single `scope_id` semantics of "planning".

**Effective Plan** — The Plan a Task reads: its own, else the one it **inherits** — its parent's effective Plan clipped to its own Time Scope, so the nearest planned node's above it, narrowed by every window between. Derived on load, never stored; climbs through Goals, Commitments, waits and containers; no opt-out. An own Plan must sit inside the inherited one, and a Task whose inherited Plan does not meet its window has an **empty** effective Plan — both are refused at write time and flagged where they already exist. Every reader uses it: Start, the Plan View, badges (fainter when inherited), the editor and the MCP (`effective_plan`).

**Active** — A Scope is active when it contains the current datetime. A Task/Goal is active when its Time Scope is active; Unscoped items are always active.

**On-exit behavior** — Set when a Task/Goal is given an *explicit* Time Scope (and inherited with the window otherwise): what happens once the item's window passes unfinished, and so what its default **Due** is — **Archive** (its Resolution reads **Missed** and it is effectively Archived, dropping from the active view; no default due) or **Keep Overdue** (the item stays live with no Resolution; its default due is its Time Scope, so it is flagged **Overdue**). Stored as `keep`/`archive`. The single-occurrence form of a Window Habit's miss policy (Archive = Archive, Keep Overdue = Owed). *Avoid*: Keep (the label before 2026-09-30).

**Due** (due scope) — The window whose end makes an unfinished Task **Overdue**. Optional and explicit on a Task, and then held within its effective Time Scope (`Due ⊆ TimeScope`, refused at write time otherwise); an Unscoped Task may carry one of its own. Without one it is derived: none while the Task is backlogged, else its effective Time Scope under Keep Overdue and none under Archive — so a child derives its due from the window it inherits. A Habit occurrence's default comes from its Habit's **Clock**, and an explicit one set on it wins.

**Overdue** — A derived **flag**, not a Resolution: the item is unfinished, its effective Archival is not Archived (a delegated Task can still be Overdue), and now is past the end of its **Due**. Computed on read; never stored. Independent of Timing — an explicit due inside an open window makes an Active item Overdue.

**Lapsed** — A derived state. For a Task, Goal or Commitment it is a **Timing**: the item's window has fully passed, finished or not (an unfinished *Archive*-on-exit item's Resolution is then **Missed**; an unfinished *Keep Overdue* one has no Resolution and is flagged **Overdue**). For a Habit iteration it is a status: a Window + Archive iteration whose window passed unfinished. Computed on read; never stored. Distinct from the deliberate goal **Archived** status (user-declared "no longer relevant").

**Person** — A knowledge-base entity representing a person.

**Event** — A knowledge-base entity representing an event.

**Thread** — A knowledge-base entity representing a concretized train of thought.

---

## Live sync

How the board travels from where it is derived to the windows that draw it ([Client Mode](docs/spec/client-mode.md#live-sync), [ADR 0020](docs/adr/0020-changed-nodes-and-board-hash.md)). Transport terms, not concepts of the board.

**Revision** — How many writes the board's host has committed in this run of it. Bumped after every committed write (undo, redo and an agent's write included), never by time passing. Every server answer carries it (`X-Arlesh-Revision`).

**Epoch** — The name of one run of the host (the server, or the app in Standalone). Revisions and sequences start again in a new one, so they are compared only within one epoch, and a new epoch always means a full load.

**Publication** — One derived board the **publisher** has given out: the board as derived at one instant (its `now`), with its **sequence**, the **revision** it holds at least, and its **board hash**. The publisher makes one after every burst of writes and when a minute's tick changes the board. `GET /board/current` and `load_mindmap` answer the latest.

**Sequence** (`seq`) — The number of a publication within its epoch, one per publication. A window applies an event only when its `seq` is the next one; any other gap means a full load.

**Changed nodes** — What a `board-changed` event carries: the board's **entries** (a row, a group of one owner's block reasons or one Task's dependency edges, or a map entry, each with a key) that differ from the previous publication, set or deleted. A move is the moved row set again; there is no move operation.

**Board hash** — The sum, wrapping at 2^32, of every entry's digest (FNV-1a 32 of the collection, the key and the entry's compact JSON). Covers the derived board as published, compared only at the same sequence, so time passing is never divergence.

**Head** — The latest publication's epoch, sequence, revision, hash and per-collection sums, which a window checks its board against periodically and when idle.

**Settle** — What a window does after a write instead of reloading: it waits until its board has reached the revision the write reached (the backend's **fence**), then carries on.

---

## Replication

Designed in [ADR 0017](docs/adr/0017-client-board-replica.md). Built: UUID identity, the server's sync surface (Change Log rows on each event, Device Snapshot, Source Hash) and the Replica itself.

**Replica** — A client's own copy of the board, running the same core as the server, in memory. It is written to storage on the startup fetch and when the app quits normally, and a launch shows that stored board first, then fetches a whole one. It is disposable: the server stays the truth, and a snapshot repairs anything. _Avoid_: cache, shadow board, local database (that is Standalone's board).

**Prediction** — A write run on the Replica before the server has answered it. What it shows is what the board will look like if the server agrees. _Avoid_: optimistic patch, speculation.

**Settling** — The moment the queue of writes drains: the Replica drops its Predictions and takes the server's rows. It waits for the **fence** (the newest revision the server answered with) to be in the events first, so the screen never shows the Prediction gone and the answer not yet in. A correct Prediction changes nothing on screen.

**Seeded Id** — An id a write's run draws from the write's seed (`X-Arlesh-Request-Id`) instead of at random, so the Replica's run and the server's make the same ids for the rows the request never named (a Flow's copies, a duplicate's children). A press that names a row they may have made differently waits until Settling.

**Local Refusal** — A write the Replica rejects. It is never sent; the user retries once the board has synced. _Avoid_: client-side validation.

**Change Log** — The server's record of which rows each revision changed, and what they became. It is what Replicas hear live changes from, and it is written by triggers into a buffer that the publisher empties into each live event (`source`): the server keeps no history of it. Unlike the Undo Journal it includes undo and redo, and it exists to tell other devices, not to reverse anything.

**Device Snapshot** — A whole board for one device, carrying no credentials. A Replica starts from one, and repairs any gap with one: a missed revision, a reconnect, a new epoch or a hash mismatch always fetches a whole board, never a catch-up by revision. _Avoid_: backup (that is the administrator's).

**Row Id** — The UUID a stored row is stored under. A caller may choose it when it creates the row (a client does, so both sides hold the same node); otherwise the server mints a UUIDv7. A row from before UUID identity keeps its old `full_id` as its Row Id, which is why short ids and links did not change. A derived row's id is a version-8 UUID, the hash of its value key, so a Row Id alone says whether a row is stored or derived. _Avoid_: row number, integer id (they no longer exist).

**Board Hash** — A fingerprint of the board's contents. A Replica compares it with the server's to catch a difference that revisions cannot show. Two exist: the derived board's (ADR 0020, for the windows) and the **Source Hash** over the replicated stored rows (a sum of per-row FNV-1a 64 digests over each row's canonical `json_object` image and `rowid`), which a Replica computes over its own copy with the same `arlesh-core` code.

---

## Not built yet

Specced, and deliberately kept, but not in the app today. Nothing above depends on them.

- **Delegation**, beyond the **Delegate** itself. No UI picks a Person as a delegate, a Delegate does not inherit down the tree (the specced rule is an override), and there is no delegate-to or delegated/undelegated filter.
- **Tag and knowledge-base-link inheritance in filtering.** A tag filter tests a node's own tags, not its ancestors'. Knowledge-base links (Person, Event, Thread, Scope) have tables but nothing writes them, and nothing filters on them.
- **Obsidian discovery.** People and Threads are not discovered from the vault; they exist only as rows created through the backend.

---

## Invariants

- An Aspect cannot be reparented, renamed, or deleted.
- A Tag cannot parent other Tags.
- Circular Task/Goal dependencies are always rejected.
- A node keeps the kind it was created as; nothing retypes it (removed by the user, 2026-09-27).
- A Commitment must have an **effective** Time Scope — its own, or inherited from a scoped ancestor. A Commitment with no scoped ancestor at all is rejected; there is no Unscoped Commitment.
- A backlogged Task hides with its whole subtree in Plan and Start, as a Frozen or Archived Project already does.
- A Task is never both backlogged and planned. Backlogging a planned Task asks first and offers to clear the Plan; planning a backlogged Task takes it out of the Backlog.
- A forced **Archived** Resolution overrides a stored **Frozen** *or* **Backlog**, flagging the conflict either way — setting an item aside does not exempt it from its own window.
- A Habit instance is never materialized by being diverged from. A per-instance child is recorded against the virtual instance; the instance stays virtual (ADR 0002).
- An iteration is resolved when every one of its non-tombstoned instances is done. **Instance children** are not instances, but an open one blocks marking its occurrence done, so the iteration stays unresolved until it is finished or archived.
- A List View row's **Path header** and its **Visible depth** partition its ancestors: every ancestor is named in exactly one of the two, never both and never neither.
- A Commitment's Verdict is never derived. Neither its children nor the passing of its window ever sets it.
- A Commitment's **Verdict Window** is the only automatic state change in the kind, and it moves **Archival**, never the Verdict: an unresolved Commitment whose window has run out archives *still unresolved*.
- **Plan** shows `broken` Commitments whose window is still open, and not `kept` ones — a commitment already broken today is a live problem until the window closes, where a kept one is settled. This mirrors no Task rule.
- A Commitment takes no part in the dependency graph, in either direction, and has no Plan, no delegate and no block reasons.
- Only a Task carries **Agentic**, and it is independent of the delegate: a Task may be agentic, delegated, both or neither. An explicit value always beats an inherited one, in either direction.
- Only a Task carries **Asynchronous** (and its optional Expectation template), and it stops at the Task it is set on: a child of an asynchronous Task is not itself asynchronous. It is independent of every other flag on the Task.
- Scope containment is evaluated on **resolved datetime boundaries** (interval containment), so it holds uniformly across canonical, exact, and multi-scope-kind windows. Scope X is "within" scope F iff X's window ⊆ F's window.
- A child item's explicit Time Scope must be **wholly contained** within its parent's Time Scope.
- A Task's Plan must be wholly contained within that task's Time Scope, and within its parent's Plan.
- Filtering by a scope returns every item whose scope is wholly contained within it.
- Flow/Habit instances (real copies and virtual instances) must satisfy containment against their **Target Node's** Time Scope. The target picker only offers scope-valid targets; editing the scope of an item that has flow children prompts the user to reconcile one side or the other.
- A Gesture is the unit of undo, never a command. Two commands inside one gesture are undone together or not at all.
- Only writes whose **source** is the user enter the Undo Stack. An MCP write is journaled and never undoable — Ctrl+Z reverses what the user did, never what an agent did.
- A write made with no Gesture open is journaled **ungrouped** and is never offered as an undo step. Forgetting to open a Gesture makes a change un-undoable; it never makes Ctrl+Z reverse a different one.
- Applying an undo or a redo is itself a write, and is never journaled. The stacks are the only record that it happened.
- Derived and materialized rows are not journaled. Undoing a gesture must not fight the code that regenerates them.
- There is one Undo Stack for the whole app. One board, one history of changes to it.
- A Tab's state is reachable only through that Tab. No action in one Tab changes the subtree root, view, filters, selection, collapsed set or viewport of another.
- The Clipboard and the theme are never per-Tab. Cutting in one Tab and pasting in another is the point of having two.
- A Saved Tab changes only when the user updates, renames, reorders or removes it; never because a Tab linked to it was changed or closed.
- A linked tab that matches follows its Saved Tab. One that has changed never loses its changes to another device.
- In a window, every pinned tab comes before every other.
- There is always at least one Tab. The gesture that would close the last one closes the window instead.
- A restored subtree root whose node no longer exists falls back to the true root rather than leaving a Tab rooted at nothing.

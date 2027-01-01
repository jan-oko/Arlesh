import { useCallback } from "react";
import { isOccurrence } from "@/utils/node-identity";
import { can } from "@/utils/capabilities";
import { useTranslation } from "react-i18next";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";
import { findNode, findParent, collectAllNodeIds } from "@/utils/mindmap-tree";
import { canAdoptChildren, canParentNewChild, isCommitmentFlow, typedChildStoredKind, validParentKinds } from "@/utils/node-meta";
import type { LeftBehindChild } from "@/api/duplicate";
import { pasteRefusal, countPasteRefusals, pasteRefusalKey, occurrenceChildrenLeftBehind, PASTE_REFUSAL } from "@/utils/paste-refusal";
import type { PasteRefusal, PasteRefusalCount } from "@/utils/paste-refusal";
import type { TypedChildKind } from "@/utils/node-meta";
import type { TaskAgentic } from "@/api/tasks";
import { storedAgenticState } from "@/utils/agentic";
import { CLIPBOARD_OP, useClipboardStore } from "@/stores/use-clipboard-store";
import { rememberCutPaste } from "@/utils/cut-restore";
import { withGesture } from "@/api/gesture";
import { getErrorMessage } from "@/api/errors";
import { useStatusCycle } from "@/hooks/use-status-cycle";
import type { OccurrencePrompt } from "@/hooks/use-occurrence-completion";

const LOG_PREFIX = "[arlesh]";

interface ClipboardEntry {
  operation: "cut" | "copy";
  nodeIds: string[];
}

interface Options {
  tree: MindmapNode;
  clipboard: ClipboardEntry | null;
  moveNode: (id: string, kind: NodeKind, parentId: string, parentKind: NodeKind, position: number) => Promise<void>;
  /** Resolves with the rows hung on Habit occurrences that the copy could not carry. */
  duplicateNode: (id: string, kind: NodeKind, targetId: string, targetKind: NodeKind, position: number) => Promise<readonly LeftBehindChild[]>;
  /**
   * Copies (`copy`) or moves `items` under `targetId`, from `position` on, as one gesture
   * operation. Resolves with what the copies could not carry.
   */
  /** *Insert parent* as one gesture operation; resolves with the new parent's node id. */
  insertParent: (nodeId: string, kind: NodeKind, parentId: string, parentKind: NodeKind) => Promise<string>;
  pasteNodes: (items: ReadonlyArray<{ id: string; kind: NodeKind }>, targetId: string, targetKind: NodeKind, position: number, copy: boolean) => Promise<readonly LeftBehindChild[]>;
  onRequestDelete: (nodeIds: string[]) => void;
  renameNode: (id: string, kind: NodeKind, title: string) => Promise<void>;
  /** `agentic` seeds a new Task's own flag; omitted, it starts in Inherit. */
  createNode: (parentId: string, parentKind: NodeKind, childKind: NodeKind, title: string, agentic?: TaskAgentic) => Promise<MindmapNode>;
  createChild: (parentId: string, parentKind: NodeKind, title: string) => Promise<MindmapNode>;
  selectNode: (id: string | null) => void;
  setClipboard: (entry: ClipboardEntry | null) => void;
  setEditingNodeId: (id: string | null) => void;
  showToast: (toast: { nodeId: string; message: string }) => void;
  /**
   * Opens a blank Flow editor under a parent. A Flow is configured before it exists — instance
   * type, window, duration — so Shift+F opens that editor instead of creating a row to rename.
   */
  onNewFlow: (parentId: string) => void;
  /**
   * Opens the same blank Flow editor with its Recurrence already switched on — a Habit, which is a
   * Flow that repeats. Shift+H: the Flow child and the "make it a Habit" switch in one step.
   */
  onNewHabit: (parentId: string) => void;
  /**
   * Opens the Commitment editor on a blank commitment under `parentId`. A Commitment is invalid
   * without a window of its own or one above it, so Shift+C asks for the window first rather than
   * posting a bare row for the backend to refuse.
   */
  onNewCommitment: (parentId: string) => void;
}

interface Result {
  /** The occurrence completion the backend is holding for confirmation, or `null`. */
  occurrencePrompt: OccurrencePrompt | null;
  /** Answers that prompt: marks the occurrence done and leaves its children in place. */
  confirmOccurrence: () => void;
  /** Declines it. Nothing was written, so nothing is undone. */
  cancelOccurrence: () => void;
  onStatusClick: (nodeId: string) => void;
  /** `Alt+Enter`: sets a Task Started, or resumes a Started one to In Progress. */
  onToggleStarted: (nodeId: string) => void;
  onCommitEdit: (nodeId: string, title: string) => void;
  onCreateChild: (nodeId: string) => void;
  onCreateTypedChild: (nodeId: string, childKind: TypedChildKind) => void;
  onCreateSibling: (nodeId: string) => void;
  onInsertParent: (nodeId: string) => void;
  onDelete: (nodeIds: string[]) => void;
  onPaste: (targetId: string) => void;
}

export function useNodeActions({
  tree, clipboard, pasteNodes, insertParent, onRequestDelete, renameNode,
  createNode, selectNode, setClipboard, setEditingNodeId, showToast, onNewFlow, onNewHabit, onNewCommitment,
}: Options): Result {
  const { t } = useTranslation(["warnings", "nodeKinds", "undo"]);
  // Advancing a status is one definition, shared with every other surface that draws the gesture
  // — the occurrence completion guard and the Backlog clearing travel with it.
  const { cycleStatus, toggleStarted, occurrencePrompt, confirmOccurrence, cancelOccurrence } = useStatusCycle({
    findNode: (id) => findNode(tree, id), showToast,
  });

  const onStatusClick = cycleStatus;

  const onCommitEdit = useCallback(
    (nodeId: string, title: string) => {
      if (title.trim() === "") { setEditingNodeId(null); return; }
      const node = findNode(tree, nodeId);
      if (node === undefined) return;
      // A rename is handed to the window's lane and shows at once, so this resolves as it is handed
      // on and a refusal puts the old title back with one toast (ADR 0012). A Flow's or a flow
      // item's rename still waits for its answer, and stays open on the title that earned a refusal.
      void renameNode(nodeId, node.kind, title.trim())
        .then(() => setEditingNodeId(null))
        .catch((err: unknown) => {
          console.error(`${LOG_PREFIX} rename failed:`, err);
          showToast({ nodeId, message: t("warnings:renameFailed", { message: getErrorMessage(err) }) });
        });
    },
    [tree, renameNode, setEditingNodeId, showToast, t],
  );

  /**
   * Why `parent` cannot take a new `childKind`, as a sentence.
   *
   * Three refusals, because three different things are wrong and a user sent to fix the wrong one
   * is worse off than one told nothing. A **folded run of Habit history** is drawn rather than
   * stored, so no kind would have worked and no other parent is being suggested. An **occurrence**
   * does hold children of its own — but only the four its attachment path can write, so a Flow
   * aimed at one is refused for a reason that has nothing to do with where Flows live. Everything
   * else is the ordinary parenting rule, stated positively so it answers "then where?".
   */
  const typedChildRefusal = useCallback(
    (parent: MindmapNode, childKind: TypedChildKind, storedKind: NodeKind): string => {
      if (isOccurrence(parent)) {
        return t("warnings:createUnderOccurrenceRefused", { child: t(`nodeKinds:${childKind}`) });
      }
      if (parent.virtual === true) return t("warnings:createUnderRepetition");
      if (storedKind === "flow_goal" && isCommitmentFlow(parent)) return t("warnings:goalItemInCommitmentFlowRefused");
      return t("warnings:typedChildRefused", {
        child: t(`nodeKinds:${childKind}`),
        parent: t(`nodeKinds:${parent.kind}`),
        parents: validParentKinds(storedKind).map((kind) => t(`nodeKinds:${kind}`)).join(", "),
      });
    },
    [t],
  );

  const onCreateTypedChild = useCallback(
    (nodeId: string, childKind: TypedChildKind) => {
      const parent = findNode(tree, nodeId);
      // The synthetic root has no row behind it to hang anything from.
      if (parent === undefined || !nodeId.includes("-")) return;

      // Refused, not relocated: putting the node somewhere other than where the user pointed is
      // worse than not creating it — and saying nothing would read as a broken key.
      //
      // Asked of the **node**, not of its kind. A kind cannot tell a real row from a drawing of
      // one, so `Shift+F` on a virtual Habit occurrence used to pass this check (a Habit whose
      // instances are Goals draws an iteration root of kind `goal`, and a Flow may sit under a
      // Goal), route straight to the Flow editor below, and post a parent id of `NaN`.
      //
      // Inside a Flow template the Task, Goal, Commitment and Expectation chords make that kind's
      // flow item, created inline like any other.
      const storedKind = typedChildStoredKind(parent.kind, childKind);
      if (!canParentNewChild(parent, storedKind)) {
        showToast({ nodeId, message: typedChildRefusal(parent, childKind, storedKind) });
        return;
      }

      // Three kinds are configured before they exist rather than named and filled in after. A Flow
      // because that is what a Flow is, and a Habit because it is a Flow that repeats; a Commitment because it is not valid without a window, so
      // posting a bare row first would only earn a refusal and leave the user at a dead end.
      if (childKind === "flow") { onNewFlow(nodeId); return; }
      if (childKind === "habit") { onNewHabit(nodeId); return; }
      // A Commitment item is configured after it exists, as every flow item is: its window is its
      // occurrences', so it is valid without one.
      if (childKind === "commitment" && storedKind === "commitment") { onNewCommitment(nodeId); return; }

      void (async () => {
        try {
          const newNode = await createNode(nodeId, parent.kind, storedKind, "");
          selectNode(newNode.id);
          setEditingNodeId(newNode.id);
        } catch (err) {
          // The backend has parenting rules of its own, and a chord that asks for something it
          // refuses must still say so: an inert key is exactly what this feature exists to avoid.
          console.error(`${LOG_PREFIX} createTypedChild failed:`, err);
          showToast({ nodeId, message: t("warnings:createFailed", { message: getErrorMessage(err) }) });
        }
      })();
    },
    [tree, createNode, onNewFlow, onNewHabit, onNewCommitment, selectNode, setEditingNodeId, showToast, t, typedChildRefusal],
  );

  /**
   * `Tab`: a **Task** child, whatever the parent — `Shift+T` without the Shift. The parent used to
   * pick the kind (a Domain under an Aspect, a Goal under a Goal, an Info under an Info), which made
   * the commonest key's result depend on where you stood. A parent that cannot hold a Task is
   * refused by the same rule, in the same words, as `Shift+T` on it — never answered with a kind
   * nobody asked for. Inside a **Flow template** that makes a Task flow item, as `Shift+T` does.
   */
  const onCreateChild = useCallback(
    (nodeId: string) => { onCreateTypedChild(nodeId, "task"); },
    [onCreateTypedChild],
  );

  const onDelete = useCallback(
    (nodeIds: string[]) => {
      const nodes = nodeIds
        .map((id) => findNode(tree, id))
        .filter((node): node is MindmapNode => node !== undefined);

      // A drawn node (a folded run, a wait's check task) has no row to delete — and the Habit's
      // template behind a folded run is emphatically not what `Delete` on it should take away. It is refused here, in the List View's words (`useListDelete` raises the same key),
      // because one gesture on one kind of node must not read two ways depending on the surface.
      // Refusing this early is the whole point: the guard used to stop at `kind !== "aspect"`, so a
      // repetition raised the confirmation and then reached `rowIdOf`, which refuses a node with no
      // row — the user answered a dialog that could only end in "delete failed".
      //
      // One repetition anywhere in the selection refuses the **whole** gesture, rather than taking
      // the real nodes and naming what was skipped the way `onPaste` does. Two reasons, and the
      // second decides it. A delete is destructive where a paste is additive, so acting on half of
      // a selection the user did not mean costs data rather than a stray copy. And the notice would
      // not be read: it is a viewport toast that fades after three seconds, and confirming a delete
      // puts the modal's overlay over the top of it — "deleted the rest, mentioned the skip" would
      // be a silent skip wearing a message, which is the thing the rule exists to forbid.
      //
      // An **Aspect** is the second node this applies to, and the reason it is here rather than
      // quietly filtered out of the delete set: the backend refuses every write to one (`domains`
      // returns `FixedAspect` on update and on delete alike), the six are seeded with the board,
      // and there is no gesture anywhere that removes one. `Delete` on an Aspect alone used to be
      // an inert key — indistinguishable from a dead one — and in a mixed selection it took
      // everything else and said nothing about what it had dropped.
      const refused = nodes.filter((node) => node.virtual === true || !can(node, "delete") || node.kind === "aspect");
      const first = refused[0];
      if (first !== undefined) {
        // One toast, both sentences: the store holds a single pending notice, so a selection that
        // trips both rules has to say both at once or say one of them into nothing.
        const messages: string[] = [];
        if (refused.some((node) => node.virtual === true && can(node, "delete"))) {
          messages.push(t("warnings:deleteRepetitionRefused"));
        }
        if (refused.some((node) => !can(node, "delete"))) messages.push(t("warnings:deleteDerivedWaitRefused"));
        if (refused.some((node) => node.kind === "aspect")) messages.push(t("warnings:deleteAspectRefused"));
        showToast({ nodeId: first.id, message: messages.join(" ") });
        return;
      }

      if (nodes.length > 0) onRequestDelete(nodes.map((node) => node.id));
    },
    [tree, onRequestDelete, showToast, t],
  );

  /**
   * One refusal line, as a sentence.
   *
   * A refusal about the node reads the same however it arose, so it takes the count alone. The
   * destination refusal is the one that has to be built, because it is the only one that used to
   * say nothing: it names the kind that was refused, what it was dropped on, and — from
   * `validParentKinds`, which is the drop rule read the other way round — where it would have gone.
   * The count's noun is the kind itself, whose plural comes from `nodeKinds`, which is why the
   * frame in `warnings` needs no plural of its own.
   */
  const refusalSentence = useCallback(
    (line: PasteRefusalCount, parentKind: NodeKind): string => {
      const key = pasteRefusalKey(line);
      // The one line that names rather than counts. The names are assembled here because the list
      // separator and the overflow tail are words, not punctuation the util should be inventing —
      // the same reason the destination refusal joins its parent labels here too.
      if (line.reason === PASTE_REFUSAL.OCCURRENCE_CHILD) {
        const names = line.named.map((title) => t("warnings:pasteSkippedName", { title }));
        if (line.unnamed > 0) names.push(t("warnings:pasteSkippedMore", { count: line.unnamed }));
        return t(key, { count: line.count, names: names.join(", ") });
      }
      if (line.reason !== PASTE_REFUSAL.HERE) return t(key, { count: line.count });
      return t(key, {
        count: line.count,
        child: t(`nodeKinds:${line.child}`, { count: line.count }),
        parent: t(`nodeKinds:${parentKind}`),
        parents: line.validParents.map((kind) => t(`nodeKinds:${kind}`)).join(", "),
      });
    },
    [t],
  );

  const onPaste = useCallback(
    (targetId: string) => {
      if (clipboard === null) return;
      const targetNode = findNode(tree, targetId);
      if (targetNode === undefined) return;

      // The destination is asked first, and as a node. A folded run of Habit history wears a kind
      // the drop rule would say yes to, and has no row for a moved node's parent link to point at.
      // Refused once here rather than once per clipboard entry: one reason, one sentence.
      if (!canAdoptChildren(targetNode)) {
        showToast({ nodeId: targetId, message: t("warnings:pasteOntoRepetitionRefused") });
        return;
      }
      const isCopy = clipboard.operation === CLIPBOARD_OP.COPY;
      // A Habit occurrence takes a node moved onto it, hung on that one iteration, but a copy is a
      // stored row made under a stored parent, and there is no copying onto an occurrence.
      if (isCopy && isOccurrence(targetNode)) {
        showToast({ nodeId: targetId, message: t("warnings:pasteCopyOntoOccurrenceRefused") });
        return;
      }

      // Every reason a node is left behind lives in `pasteRefusal`, which the drag-and-drop rule is
      // only one of: an Aspect is fixed wherever you point, a Habit repetition has no row behind it
      // to copy, a Commitment has no duplicate at all (what a copy of a recorded Verdict means has
      // never been decided), and a flow item's Cycle Scope is an offset into its own Flow's window,
      // which another Flow's does not share. Refused here rather than in `duplicateNode` so each one
      // is *said*, instead of the copy failing where nothing is watching.
      const refusals: PasteRefusal[] = [];
      const nodeIds = clipboard.nodeIds.filter((id) => {
        const refusal = pasteRefusal(tree, id, targetNode, isCopy);
        if (refusal === null) return true;
        refusals.push(refusal);
        return false;
      });
      // One toast carrying every reason, never one call per reason: the store holds a single pending
      // toast, so a second `showToast` would overwrite the first and the node it spoke for would be
      // dropped in silence — exactly what this message exists to prevent. So the skips are said
      // once the paste is over, together with the one skip only the copy itself can report: a row
      // hung on a Habit occurrence, which the copy cannot carry because the occurrence is derived.
      const sayRefusals = (more: readonly PasteRefusal[]): string => {
        const all = [...refusals, ...more];
        return all.length === 0
          ? ""
          : countPasteRefusals(all)
            .map((line) => refusalSentence(line, targetNode.kind))
            .join(" ");
      };
      if (nodeIds.length === 0) {
        const skipped = sayRefusals([]);
        if (skipped !== "") showToast({ nodeId: targetId, message: skipped });
        return;
      }
      const selectedSet = new Set(nodeIds);

      // Keep only top-level nodes (no ancestor in the selected set)
      const topLevel = nodeIds.filter((id) => {
        let parent = findParent(tree, id);
        while (parent !== null) {
          if (selectedSet.has(parent.id)) return false;
          parent = findParent(tree, parent.id);
        }
        return true;
      });

      // Sort by tree pre-order so relative order is preserved
      const treeOrder = collectAllNodeIds(tree);
      topLevel.sort((a, b) => treeOrder.indexOf(a) - treeOrder.indexOf(b));

      const basePosition =
        targetNode.children.length > 0
          ? Math.max(...targetNode.children.map((c) => c.position)) + 1
          : 0;

      // One Gesture around every write the paste makes, so five pasted nodes are one Ctrl+Z rather
      // than five. This is the run the whole granularity design exists for.
      const label = isCopy
        ? t("undo:gestures.paste", { count: topLevel.length })
        : t("undo:gestures.move", { count: topLevel.length });
      // A copy reports what it could not carry; a cut re-points one parent link and the whole
      // subtree follows, occurrence children included.
      const leftBehind: LeftBehindChild[] = [];
      // One gesture operation: every copy or move in one request, so one transaction and one undo
      // step here and against a server alike.
      const items = topLevel.flatMap((nodeId) => {
        const sourceNode = findNode(tree, nodeId);
        return sourceNode === undefined ? [] : [{ id: nodeId, kind: sourceNode.kind }];
      });
      // A pasted cut ends now, not when the write does: the backend shows the nodes under their
      // new parent before it writes them, and the marks go as they move.
      const cut = isCopy ? null : clipboard;
      if (cut !== null) {
        setClipboard(null);
        rememberCutPaste(cut);
      }
      void withGesture(label, async () => {
        leftBehind.push(...await pasteNodes(items, targetId, targetNode.kind, basePosition, isCopy));
      }).then(() => {
        const skipped = sayRefusals(occurrenceChildrenLeftBehind(leftBehind));
        if (skipped !== "") showToast({ nodeId: targetId, message: skipped });
      }).catch((err: unknown) => {
        console.error(`${LOG_PREFIX} paste failed:`, err);
        // A refused paste leaves the cut as it was, unless something else was cut or copied since.
        if (cut !== null && useClipboardStore.getState().clipboard === null) setClipboard(cut);
        // Every refusal the *backend* raises — a CHECK constraint, a cycle, a foreign key — used
        // to reach the user as nothing at all: a board that silently did not change, which is
        // worse than a wrong reason or a generic one.
        //
        // It is said together with every skip this same gesture collected, including what the
        // copies that did land left behind, in the order they happened: one toast, nothing unsaid.
        const skipped = sayRefusals(occurrenceChildrenLeftBehind(leftBehind));
        const failure = t("warnings:pasteFailed", { message: getErrorMessage(err) });
        showToast({ nodeId: targetId, message: skipped === "" ? failure : `${skipped} ${failure}` });
      });
    },
    [clipboard, tree, pasteNodes, setClipboard, showToast, refusalSentence, t],
  );

  const onCreateSibling = useCallback(
    (nodeId: string) => {
      const node = findNode(tree, nodeId);
      if (node === undefined) return;
      // The six Aspects are seeded with the board and the backend refuses every write to one, so
      // there is no seventh to create alongside this. Said, not skipped: the chord used to be an
      // inert key here, which reads as a broken one.
      if (node.kind === "aspect") {
        showToast({ nodeId, message: t("warnings:siblingAspectRefused") });
        return;
      }
      const parent = findParent(tree, nodeId);
      if (parent === null || parent.id === "root") return;
      // The sibling carries over the source Task's **own stored** Agentic flag. Sharing a parent
      // already gives it whatever that parent has; what it would otherwise lose is the answer the
      // source gave itself, so a Task you deliberately marked agentic used to produce a sibling
      // that was not.
      //
      // The stored column, never `isAgentic`'s resolved value: copying what the source *reads as*
      // would freeze an inherited "yes" into an explicit one on the sibling, quietly cutting it
      // off from the ancestor that was deciding for it. An unset source stays unset here.
      const agentic = node.kind === "task" ? storedAgenticState(node.agentic) : undefined;
      void (async () => {
        try {
          const newNode = await createNode(parent.id, parent.kind, node.kind, "", agentic);
          selectNode(newNode.id);
          setEditingNodeId(newNode.id);
        } catch (err) {
          console.error(`${LOG_PREFIX} createSibling failed:`, err);
          showToast({ nodeId, message: t("warnings:createFailed", { message: getErrorMessage(err) }) });
        }
      })();
    },
    [tree, createNode, selectNode, setEditingNodeId, showToast, t],
  );

  const onInsertParent = useCallback(
    (nodeId: string) => {
      const node = findNode(tree, nodeId);
      if (node === undefined) return;
      // An Aspect is the top of the board: it has nothing above it but the root, and the backend
      // would refuse the move even if a parent were created for it.
      if (node.kind === "aspect") {
        showToast({ nodeId, message: t("warnings:insertParentAspectRefused") });
        return;
      }
      const parent = findParent(tree, nodeId);
      if (parent === null || parent.id === "root") return;
      // Two writes — the new parent, then the move under it. Without a Gesture, undoing would take
      // back the move and leave an empty node behind.
      void (async () => {
        try {
          // One gesture operation: the new parent and the move under it in one request, so
          // undoing it can never leave an empty node behind.
          const newNodeId = await withGesture(t("undo:gestures.insertParent"), () =>
            insertParent(nodeId, node.kind, parent.id, parent.kind));
          selectNode(newNodeId);
          setEditingNodeId(newNodeId);
        } catch (err) {
          console.error(`${LOG_PREFIX} insertParent failed:`, err);
          showToast({ nodeId, message: t("warnings:insertParentFailed", { message: getErrorMessage(err) }) });
        }
      })();
    },
    [tree, insertParent, selectNode, setEditingNodeId, showToast, t],
  );

  return {
    onStatusClick, onToggleStarted: toggleStarted, onCommitEdit, onCreateChild, onCreateTypedChild, onCreateSibling,
    onInsertParent, onDelete, onPaste,
    occurrencePrompt, confirmOccurrence, cancelOccurrence,
  };
}

import { useCallback, useEffect, useRef, useState } from "react";
import { createStore, type StoreApi } from "zustand/vanilla";
import type { MindmapNode } from "@/utils/tree-layout";
import { findNode } from "@/utils/mindmap-tree";
import { carriedNodeIds, planDrop } from "@/utils/drag-plan";
import type { PasteRefusal } from "@/utils/paste-refusal";

const DRAG_THRESHOLD = 4;

interface DragGesture {
  nodeId: string;
  startX: number;
  startY: number;
  committed: boolean;
  /** What the drag is of: the selection if the grabbed node is in it, else that node. */
  sources: readonly string[];
  /** The node the pointer was last over, so a move within it resolves nothing again. */
  hoveredId: string | null;
}

/**
 * Where the ghost is drawn. Held apart from React state, and read by the ghost alone: a pointer
 * move must not re-render the board, which on a large one takes long enough to freeze the drag.
 */
export type GhostPosition = StoreApi<{ at: { x: number; y: number } | null }>;

/** The nodes on screen as being dragged. */
interface Carried {
  /** The grabbed node, or the carried one it travels with: what the ghost draws. */
  primaryId: string;
  ids: ReadonlySet<string>;
}

/** A drop onto a target that takes at least one of the dragged nodes. */
export interface DragDrop {
  ids: readonly string[];
  targetId: string;
  /** The first of the consecutive positions they land at, after the target's other children. */
  position: number;
  refusals: readonly PasteRefusal[];
}

export interface DragState {
  dragSourceId: string | null;
  dragSourceIds: ReadonlySet<string>;
  /** How many nodes the drag carries. */
  dragCount: number;
  dragTargetId: string | null;
  ghost: GhostPosition;
}

interface Options {
  tree: MindmapNode;
  /** The tree on the canvas, which alone holds the folded Habit runs. */
  drawnTree: MindmapNode;
  selectedNodeIds: ReadonlySet<string>;
  onDrop: (drop: DragDrop) => void;
}

/** The drag's three steps, as a pointer other than the mouse drives them — a finger, on a touchscreen. */
export interface DragControls {
  onDragStart: (id: string, startX: number, startY: number) => void;
  /** The pointer is at `(x, y)`: commits the drag once it has moved far enough, and lights the target. */
  onDragMove: (x: number, y: number) => void;
  /** The pointer let go at `(x, y)`: drops onto the target there, if it takes any of the nodes. */
  onDragEnd: (x: number, y: number) => void;
}

const NOTHING: ReadonlySet<string> = new Set();

function carry(tree: MindmapNode, grabbedId: string, sources: readonly string[]): Carried {
  const ids = carriedNodeIds(tree, sources);
  const primaryId = ids.find((id) => {
    const node = findNode(tree, id);
    return node !== undefined && findNode(node, grabbedId) !== undefined;
  });
  return { primaryId: primaryId ?? grabbedId, ids: new Set(ids.length > 0 ? ids : [grabbedId]) };
}

/**
 * Takes the click a browser makes of a mouse drag that ends over the canvas, which would otherwise
 * read as a click on empty canvas and drop the selection.
 */
function swallowNextClick(): void {
  const swallow = (event: MouseEvent) => event.stopPropagation();
  window.addEventListener("click", swallow, { capture: true, once: true });
  // The click, if there is one, follows the mouseup in the same task.
  setTimeout(() => window.removeEventListener("click", swallow, { capture: true }), 0);
}

/**
 * For a drag given up while the button is still down: takes the click its release will make. A new
 * press first means that release never arrived, so there is nothing left to take.
 */
function swallowReleaseClick(): void {
  const release = () => { disarm(); swallowNextClick(); };
  const disarm = () => {
    window.removeEventListener("mouseup", release, { capture: true });
    window.removeEventListener("mousedown", disarm, { capture: true });
  };
  window.addEventListener("mouseup", release, { capture: true });
  window.addEventListener("mousedown", disarm, { capture: true });
}

const LEFT_BUTTON = 0;
/** The left button's bit in `MouseEvent.buttons`. */
const LEFT_HELD = 1;

export function useDrag(
  { tree, drawnTree, selectedNodeIds, onDrop }: Options,
): DragState & DragControls {
  const [carried, setCarried] = useState<Carried | null>(null);
  const [dragTargetId, setDragTargetId] = useState<string | null>(null);
  const [ghost] = useState<GhostPosition>(() => createStore(() => ({ at: null })));
  const gestureRef = useRef<DragGesture | null>(null);
  // The move and drop steps, rebuilt with the tree they resolve targets in; the mouse listeners and
  // the touch controls below both call the current ones.
  const stepsRef = useRef<{
    moveTo: (x: number, y: number) => void;
    endAt: (x: number, y: number) => void;
    /** Gives a committed drag up; whether there was one. */
    cancel: () => boolean;
  } | null>(null);
  const onDragMove = useCallback((x: number, y: number) => stepsRef.current?.moveTo(x, y), []);
  const onDragEnd = useCallback((x: number, y: number) => stepsRef.current?.endAt(x, y), []);

  const onDragStart = useCallback((id: string, startX: number, startY: number) => {
    gestureRef.current = { nodeId: id, startX, startY, committed: false, sources: [id], hoveredId: null };
  }, []);

  // Subscribed once, unlike the rest: the view's own Escape (deselect) listens on the same target
  // and phase, and an earlier listener stays ahead of the ones that re-subscribe as the board changes.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || stepsRef.current?.cancel() !== true) return;
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    window.addEventListener("keydown", handleKeyDown, { capture: true });
    return () => window.removeEventListener("keydown", handleKeyDown, { capture: true });
  }, []);

  useEffect(() => {
    function nodeIdAtPoint(x: number, y: number): string | null {
      const el = document.elementFromPoint(x, y);
      return el?.closest("[data-node-id]")?.getAttribute("data-node-id") ?? null;
    }

    // A drag says "not here" by not lighting the node up, which is the whole gesture's own feedback
    // and is on screen the entire time it is wrong — so this is the one place a refusal of every
    // node needs no toast. What it must not do is offer a drop the write cannot make.
    function resolveDrop(gesture: DragGesture, targetId: string | null): DragDrop | null {
      if (targetId === null) return null;
      const plan = planDrop(tree, drawnTree, gesture.sources, targetId);
      const target = findNode(tree, targetId);
      if (plan === null || target === undefined) return null;
      const positions = target.children.filter((c) => !plan.moving.includes(c.id)).map((c) => c.position);
      const position = positions.length > 0 ? Math.max(...positions) + 1 : 0;
      return { ids: plan.moving, targetId, position, refusals: plan.refusals };
    }

    function commit(gesture: DragGesture) {
      gesture.committed = true;
      gesture.sources = selectedNodeIds.has(gesture.nodeId) ? [...selectedNodeIds] : [gesture.nodeId];
      setCarried(carry(tree, gesture.nodeId, gesture.sources));
      document.body.style.cursor = "grabbing";
    }

    function moveTo(x: number, y: number) {
      const gesture = gestureRef.current;
      if (gesture === null) return;
      if (!gesture.committed) {
        if (Math.hypot(x - gesture.startX, y - gesture.startY) < DRAG_THRESHOLD) return;
        commit(gesture);
      }
      ghost.setState({ at: { x, y } });
      const hoveredId = nodeIdAtPoint(x, y);
      if (hoveredId === gesture.hoveredId) return;
      gesture.hoveredId = hoveredId;
      setDragTargetId(resolveDrop(gesture, hoveredId)?.targetId ?? null);
    }

    /** Ends the gesture, dropping nothing. */
    function reset() {
      gestureRef.current = null;
      document.body.style.cursor = "";
      setCarried(null);
      ghost.setState({ at: null });
      setDragTargetId(null);
    }

    function endAt(x: number, y: number) {
      const gesture = gestureRef.current;
      if (gesture === null) return;
      reset();
      if (!gesture.committed) return;
      const drop = resolveDrop(gesture, nodeIdAtPoint(x, y));
      if (drop !== null) onDrop(drop);
    }

    function cancel(): boolean {
      if (gestureRef.current?.committed !== true) return false;
      reset();
      swallowReleaseClick();
      return true;
    }

    stepsRef.current = { moveTo, endAt, cancel };
    const handleMouseMove = (e: MouseEvent) => {
      // The release was lost (a native drag, a stalled window): no button, so no drag.
      if (gestureRef.current !== null && (e.buttons & LEFT_HELD) === 0) reset();
      else moveTo(e.clientX, e.clientY);
    };
    const handleMouseUp = (e: MouseEvent) => {
      // Releasing the middle button, which pans the canvas under a drag, drops nothing.
      if (e.button !== LEFT_BUTTON) return;
      const dragged = gestureRef.current;
      if (dragged?.committed === true && selectedNodeIds.has(dragged.nodeId)) swallowNextClick();
      endAt(e.clientX, e.clientY);
    };
    // A left press while a gesture is still open means its release was lost. Caught before the
    // canvas sees it, or it would start a pan under the ghost.
    const handleMouseDown = (e: MouseEvent) => {
      const gesture = gestureRef.current;
      if (e.button !== LEFT_BUTTON || gesture === null) return;
      reset();
      if (!gesture.committed) return;
      e.preventDefault();
      e.stopPropagation();
      swallowReleaseClick();
    };
    // WebKit starts a text selection, or a drag of one already there, from a press on a node; the
    // latter takes the pointer and the release never arrives.
    const refuseNative = (e: Event) => {
      if (gestureRef.current !== null) e.preventDefault();
    };

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    window.addEventListener("mousedown", handleMouseDown, { capture: true });
    window.addEventListener("blur", reset);
    window.addEventListener("selectstart", refuseNative, { capture: true });
    window.addEventListener("dragstart", refuseNative, { capture: true });
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
      window.removeEventListener("mousedown", handleMouseDown, { capture: true });
      window.removeEventListener("blur", reset);
      window.removeEventListener("selectstart", refuseNative, { capture: true });
      window.removeEventListener("dragstart", refuseNative, { capture: true });
    };
  }, [tree, drawnTree, selectedNodeIds, onDrop, ghost]);

  return {
    dragSourceId: carried?.primaryId ?? null,
    dragSourceIds: carried?.ids ?? NOTHING,
    dragCount: carried?.ids.size ?? 0,
    dragTargetId, ghost, onDragStart, onDragMove, onDragEnd,
  };
}

import { useCallback, useEffect, useRef, useState } from "react";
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
}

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
  ghostPos: { x: number; y: number } | null;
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

export function useDrag(
  { tree, drawnTree, selectedNodeIds, onDrop }: Options,
): DragState & DragControls {
  const [carried, setCarried] = useState<Carried | null>(null);
  const [dragTargetId, setDragTargetId] = useState<string | null>(null);
  const [ghostPos, setGhostPos] = useState<{ x: number; y: number } | null>(null);
  const gestureRef = useRef<DragGesture | null>(null);
  // The move and drop steps, rebuilt with the tree they resolve targets in; the mouse listeners and
  // the touch controls below both call the current ones.
  const stepsRef = useRef<{ moveTo: (x: number, y: number) => void; endAt: (x: number, y: number) => void } | null>(null);
  const onDragMove = useCallback((x: number, y: number) => stepsRef.current?.moveTo(x, y), []);
  const onDragEnd = useCallback((x: number, y: number) => stepsRef.current?.endAt(x, y), []);

  const onDragStart = useCallback((id: string, startX: number, startY: number) => {
    gestureRef.current = { nodeId: id, startX, startY, committed: false, sources: [id] };
  }, []);

  useEffect(() => {
    function nodeIdAtPoint(x: number, y: number): string | null {
      const el = document.elementFromPoint(x, y);
      return el?.closest("[data-node-id]")?.getAttribute("data-node-id") ?? null;
    }

    // A drag says "not here" by not lighting the node up, which is the whole gesture's own feedback
    // and is on screen the entire time it is wrong — so this is the one place a refusal of every
    // node needs no toast. What it must not do is offer a drop the write cannot make.
    function resolveDrop(gesture: DragGesture, x: number, y: number): DragDrop | null {
      const targetId = nodeIdAtPoint(x, y);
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
      setGhostPos({ x, y });
      setDragTargetId(resolveDrop(gesture, x, y)?.targetId ?? null);
    }

    function endAt(x: number, y: number) {
      const gesture = gestureRef.current;
      if (gesture === null) return;
      gestureRef.current = null;
      document.body.style.cursor = "";
      setCarried(null);
      setGhostPos(null);
      setDragTargetId(null);
      if (!gesture.committed) return;
      const drop = resolveDrop(gesture, x, y);
      if (drop !== null) onDrop(drop);
    }

    stepsRef.current = { moveTo, endAt };
    const handleMouseMove = (e: MouseEvent) => moveTo(e.clientX, e.clientY);
    const handleMouseUp = (e: MouseEvent) => {
      const dragged = gestureRef.current;
      if (dragged?.committed === true && selectedNodeIds.has(dragged.nodeId)) swallowNextClick();
      endAt(e.clientX, e.clientY);
    };

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
    };
  }, [tree, drawnTree, selectedNodeIds, onDrop]);

  return {
    dragSourceId: carried?.primaryId ?? null,
    dragSourceIds: carried?.ids ?? NOTHING,
    dragCount: carried?.ids.size ?? 0,
    dragTargetId, ghostPos, onDragStart, onDragMove, onDragEnd,
  };
}

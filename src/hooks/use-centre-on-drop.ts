import { useCallback, useEffect, useRef, useState } from "react";
import type { DragDrop } from "@/components/MindmapView/use-drag";
import type { MindmapCanvasHandle } from "@/components/MindmapCanvas/MindmapCanvas";
import { findNode } from "@/utils/mindmap-tree";
import type { MindmapNode, Position } from "@/utils/tree-layout";

type Canvas = Pick<MindmapCanvasHandle, "centerOnPoint" | "userMoves">;

/** A drop that landed; `moved` resolves `false` if it was cancelled or refused. */
export interface LandedDrop {
  drop: DragDrop;
  moved: Promise<boolean>;
}

interface Options {
  /** The latest drop, or `null` before the first. */
  landed: LandedDrop | null;
  tree: MindmapNode;
  positions: ReadonlyMap<string, Position>;
  canvasRef: { readonly current: Canvas | null };
  tabId: string;
  isDragging: boolean;
}

/** A drop the canvas still owes a centring. */
interface Pending {
  drop: DragDrop;
  tabId: string;
  /** The canvas's count of the user's own pans and zooms as the drop landed. */
  userMoves: number;
  /** Where the target was last centred, or `null` before the first centring. */
  centred: Position | null;
  /** The write has been answered and the board holds it. */
  answered: boolean;
}

/** Whether `tree` shows the moved nodes where the drop put them. */
function isDrawn(tree: MindmapNode, drop: DragDrop): boolean {
  const target = findNode(tree, drop.targetId);
  return drop.ids.every((id, index) =>
    target?.children.some((child) => child.id === id && child.position === drop.position + index) === true);
}

/**
 * Centres the canvas on the node a drop landed on, at the zoom it has, when the moved board is first
 * drawn — again only if the target moves before the write is answered. The user's own pan or zoom,
 * another drag and another tab all take the canvas back.
 *
 * Returns whether a centring is still owed, which any other automatic move of the canvas yields to.
 * That is current only in effects declared after this hook.
 */
export function useCentreOnDrop({ landed, tree, positions, canvasRef, tabId, isDragging }: Options): () => boolean {
  const pending = useRef<Pending | null>(null);
  const taken = useRef<LandedDrop | null>(null);
  const [answers, setAnswers] = useState(0);

  useEffect(() => {
    if (landed === null || taken.current === landed) return;
    taken.current = landed;
    const owed: Pending = {
      drop: landed.drop, tabId, userMoves: canvasRef.current?.userMoves() ?? 0, centred: null, answered: false,
    };
    pending.current = owed;
    void landed.moved.then((moved) => {
      if (pending.current !== owed) return;
      if (!moved) { pending.current = null; return; }
      owed.answered = true;
      setAnswers((count) => count + 1);
    });
  }, [landed, canvasRef, tabId]);

  useEffect(() => {
    const owed = pending.current;
    if (owed === null) return;
    const canvas = canvasRef.current;
    if (canvas === null || isDragging || owed.tabId !== tabId || canvas.userMoves() !== owed.userMoves) {
      pending.current = null;
      return;
    }
    if (!owed.answered && !isDrawn(tree, owed.drop)) return;
    const at = positions.get(owed.drop.targetId);
    if (at !== undefined && (owed.centred?.x !== at.x || owed.centred.y !== at.y)) {
      canvas.centerOnPoint(at.x, at.y);
      owed.centred = at;
    }
    if (owed.answered) pending.current = null;
  }, [landed, tree, positions, answers, tabId, isDragging, canvasRef]);

  return useCallback(() => pending.current !== null, []);
}

import { useCallback, useEffect, useRef, useState } from "react";
import type { MindmapCanvasHandle } from "@/components/MindmapCanvas/MindmapCanvas";
import { findNode } from "@/utils/mindmap-tree";
import type { MindmapNode, Position } from "@/utils/tree-layout";

type Canvas = Pick<MindmapCanvasHandle, "centerOnPoint" | "userMoves">;

/** Nodes put under a node by a drop or a paste; `moved` resolves `false` if it was cancelled or refused. */
export interface Landing {
  targetId: string;
  /** The first of the consecutive positions they take under the target. */
  position: number;
  count: number;
  /** The nodes, in position order, when they keep their ids: a move. A copy's are not known. */
  ids?: readonly string[];
  moved: Promise<boolean>;
}

interface Options {
  /** The latest drop or paste, or `null` before the first. */
  landed: Landing | null;
  tree: MindmapNode;
  positions: ReadonlyMap<string, Position>;
  canvasRef: { readonly current: Canvas | null };
  tabId: string;
  isDragging: boolean;
}

/** A landing the canvas still owes a centring. */
interface Pending {
  landing: Landing;
  tabId: string;
  /** The canvas's count of the user's own pans and zooms as the nodes landed. */
  userMoves: number;
  /** Where the target was last centred, or `null` before the first centring. */
  centred: Position | null;
  /** The write has been answered and the board holds it. */
  answered: boolean;
}

/** Whether `tree` shows the landed nodes where they were put. */
function isDrawn(tree: MindmapNode, { targetId, position, count, ids }: Landing): boolean {
  const children = findNode(tree, targetId)?.children ?? [];
  return Array.from({ length: count }, (_, index) => index).every((index) => children.some(
    (child) => child.position === position + index && (ids === undefined || child.id === ids[index])));
}

/**
 * Centres the canvas on the node a drop or a paste landed on, at the zoom it has, when the nodes are
 * first drawn there — again only if the target moves before the write is answered. The user's own pan or zoom,
 * another drag and another tab all take the canvas back.
 *
 * Returns whether a centring is still owed, which any other automatic move of the canvas yields to.
 * That is current only in effects declared after this hook.
 */
export function useCentreOnLanding({ landed, tree, positions, canvasRef, tabId, isDragging }: Options): () => boolean {
  const pending = useRef<Pending | null>(null);
  const taken = useRef<Landing | null>(null);
  const [answers, setAnswers] = useState(0);

  useEffect(() => {
    if (landed === null || taken.current === landed) return;
    taken.current = landed;
    const owed: Pending = {
      landing: landed, tabId, userMoves: canvasRef.current?.userMoves() ?? 0, centred: null, answered: false,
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
    if (!owed.answered && !isDrawn(tree, owed.landing)) return;
    const at = positions.get(owed.landing.targetId);
    if (at !== undefined && (owed.centred?.x !== at.x || owed.centred.y !== at.y)) {
      canvas.centerOnPoint(at.x, at.y);
      owed.centred = at;
    }
    if (owed.answered) pending.current = null;
  }, [landed, tree, positions, answers, tabId, isDragging, canvasRef]);

  return useCallback(() => pending.current !== null, []);
}

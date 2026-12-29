import { useRef, useState } from "react";
import { useTouchGestures } from "@/hooks/use-touch-gestures";
import type { SearchableNode } from "@/utils/mindmap-tree";
import type { MindmapNode } from "@/utils/tree-layout";
import ResultContent from "./ResultContent";
import SwipeUnder from "./SwipeUnder";
import styles from "./TouchResultList.module.css";

const ID_ATTRIBUTE = "data-result-id";

interface Props {
  results: readonly SearchableNode[];
  /** The highlighted result's place. */
  active: number;
  details: ReadonlyMap<string, string>;
  /** The board's node behind a result. */
  nodeOf: (id: string) => MindmapNode | undefined;
  onOpen: (id: string) => void;
  onEdit: (id: string) => void;
  onShowCard: (id: string) => void;
  onStep: (id: string) => void;
}

/**
 * The search's results under a finger (`docs/spec/touch.md`): a tap goes to one, a hold edits it
 * when the finger lifts, a swipe right steps its status and a swipe left shows its card.
 */
export default function TouchResultList({ results, active, details, nodeOf, onOpen, onEdit, onShowCard, onStep }: Props) {
  const listRef = useRef<HTMLUListElement>(null);
  const [slid, setSlid] = useState<{ id: string; dx: number } | null>(null);
  const [heldId, setHeldId] = useState<string | null>(null);

  const onRow = (run: (id: string) => void) => (id: string | null) => { if (id !== null) run(id); };

  useTouchGestures(listRef, {
    onTap: onRow(onOpen),
    onDoubleTap: onRow(onOpen),
    onLongPress: onEdit,
    onFlickUp: () => undefined,
    onSwipe: (id, direction) => onRow(direction === "right" ? onStep : onShowCard)(id),
    defersTap: () => false,
    follow: {
      slide: (id, dx) => setSlid(dx === null ? null : { id, dx }),
      hold: setHeldId,
    },
  }, { idAttribute: ID_ATTRIBUTE, enabled: true });

  return (
    <ul ref={listRef} className={styles.results}>
      {results.map((result, i) => {
        const dx = slid?.id === result.id ? slid.dx : 0;
        const node = dx === 0 ? undefined : nodeOf(result.id);
        const lit = i === active || heldId === result.id;
        return (
          <li key={result.id} className={styles.item}>
            {node !== undefined && <SwipeUnder node={node} dx={dx} />}
            <div
              {...{ [ID_ATTRIBUTE]: result.id }}
              className={`${styles.row}${lit ? ` ${styles.lit}` : ""}${dx === 0 ? "" : ` ${styles.sliding}`}`}
              style={dx === 0 ? undefined : { transform: `translateX(${dx}px)` }}
              // The search box keeps the keyboard. A touch never gets as far as a click here (the
              // gestures take it), so a click is assistive technology's activation.
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => onOpen(result.id)}
            >
              <ResultContent node={result} detail={details.get(result.id)} />
            </div>
          </li>
        );
      })}
    </ul>
  );
}

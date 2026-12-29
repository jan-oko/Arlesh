import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { NodeKind } from "@/utils/tree-layout";
import type { SearchableNode } from "@/utils/mindmap-tree";
import { disambiguations } from "@/utils/search-disambiguation";
import { useInputCapture } from "@/hooks/use-input-capture";
import { useTouchLayout } from "@/hooks/use-media-query";
import type { MindmapNode } from "@/utils/tree-layout";
import SearchModalShell from "@/components/SearchModalShell/SearchModalShell";
import ResultContent from "./ResultContent";
import TouchResultList from "./TouchResultList";
import styles from "./NodeSearchModal.module.css";

export type { SearchableNode };

interface Props {
  nodes: SearchableNode[];
  onSelect: (id: string) => void;
  /** `Alt+Enter` on the highlighted row: what `Enter` does to it in the views. The search stays open. */
  onCycle?: (id: string) => void;
  /** `Alt+E`: open its editor over the search. */
  onEdit?: (id: string) => void;
  /** `Alt+S`: show it as a card over the search. */
  onShowCard?: (id: string) => void;
  /** The board's node behind a result. Given, the touch layout's rows take gestures for the three
   * above (`TouchResultList`). */
  nodeOf?: (id: string) => MindmapNode | undefined;
  /** Something is drawn over the search: it has the keyboard, and the search box takes it back after. */
  covered?: boolean;
  onClose: () => void;
}

const MAX_RESULTS = 50;

// Primary sort order for results, by kind. Kinds not listed sort after these, in their original order.
const KIND_ORDER: NodeKind[] = ["aspect", "project", "domain", "flow", "goal", "task", "info"];
function kindRank(kind: NodeKind): number {
  const i = KIND_ORDER.indexOf(kind);
  return i === -1 ? KIND_ORDER.length : i;
}

/** A row `Alt+Enter` has acted on, held where it was: its new status may take it out of the list. */
interface HeldRow {
  node: SearchableNode;
  index: number;
}

/** Alt and nothing else, on the physical key, so a layout where the chord types another character
 * (or none) still reaches it. */
function isAltOnly(event: React.KeyboardEvent): boolean {
  return event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
}

/**
 * Ctrl+O node search: type to filter nodes by title, select one to enter it as the display subtree.
 * The highlighted row also takes `Alt+Enter` (cycle it), `Alt+E` (edit it) and `Alt+S` (its card);
 * in the touch layout a swipe right, a hold and a swipe left on any row do the same.
 */
export default function NodeSearchModal({ nodes, onSelect, onCycle, onEdit, onShowCard, nodeOf, covered = false, onClose }: Props) {
  useInputCapture();
  const { t } = useTranslation(["common"]);
  const touchLayout = useTouchLayout();
  const touch = touchLayout && nodeOf !== undefined;
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [held, setHeld] = useState<HeldRow | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (covered) inputRef.current?.blur();
    else inputRef.current?.focus();
  }, [covered]);

  const results = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (q === "") return []; // nothing until the user types
    const matches = nodes.filter((n) => n.title.toLowerCase().includes(q));
    // Stable sort by kind keeps tree order within each kind.
    const sorted = [...matches].sort((a, b) => kindRank(a.kind) - kindRank(b.kind)).slice(0, MAX_RESULTS);
    if (held !== null && !sorted.some((n) => n.id === held.node.id)) sorted.splice(held.index, 0, held.node);
    return sorted;
  }, [nodes, query, held]);

  const details = useMemo(() => disambiguations(results), [results]);
  const hasQuery = query.trim() !== "";
  const clampedActive = Math.min(active, Math.max(0, results.length - 1));

  function commit(index: number) {
    const node = results[index];
    if (node !== undefined) onSelect(node.id);
  }

  /** Runs `act` on a touched result, which becomes the highlighted one. */
  function onTouched(id: string, act: (node: SearchableNode, index: number) => void) {
    const index = results.findIndex((n) => n.id === id);
    const node = results[index];
    if (node === undefined) return;
    moveTo(index);
    act(node, index);
  }

  /** Steps a row's status, holding it where it is. */
  function step(node: SearchableNode, index: number) {
    setHeld({ node, index });
    onCycle?.(node.id);
  }

  /** The `Alt` chords on the highlighted row; `false` when the event is none of them. */
  function handleRowChord(event: React.KeyboardEvent): boolean {
    if (!isAltOnly(event)) return false;
    const isChord = event.key === "Enter" || event.code === "KeyE" || event.code === "KeyS";
    if (!isChord) return false;
    event.preventDefault();
    const node = results[clampedActive];
    if (node === undefined) return true;
    if (event.key === "Enter") { step(node, clampedActive); return true; }
    if (event.code === "KeyS") { onShowCard?.(node.id); return true; }
    onEdit?.(node.id);
    return true;
  }

  /** Moving off the held row lets it go. */
  function moveTo(index: number) {
    setHeld(null);
    setActive(index);
  }

  function handleKeyDown(event: React.KeyboardEvent) {
    if (handleRowChord(event)) return;
    if (event.key === "Escape") { event.preventDefault(); onClose(); return; }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveTo(Math.min(clampedActive + 1, results.length - 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveTo(Math.max(clampedActive - 1, 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      commit(clampedActive);
    }
  }

  return (
    <SearchModalShell
      label={t("common:searchNodesPlaceholder")}
      placeholder={t("common:searchNodesPlaceholder")}
      query={query}
      onQueryChange={(next) => { setQuery(next); moveTo(0); }}
      onKeyDown={handleKeyDown}
      onClose={onClose}
      inputRef={inputRef}
      touchSheet={touch}
    >
      {hasQuery && results.length === 0 && <div className={styles.empty}>{t("common:noResults")}</div>}
      {touchLayout && nodeOf !== undefined && results.length > 0 && (
        <TouchResultList
          results={results} active={clampedActive} details={details} nodeOf={nodeOf}
          onOpen={onSelect}
          onEdit={(id) => onTouched(id, (node) => onEdit?.(node.id))}
          onShowCard={(id) => onTouched(id, (node) => onShowCard?.(node.id))}
          onStep={(id) => onTouched(id, step)}
        />
      )}
      {!touch && results.length > 0 && (
        <ul className={styles.results}>
          {results.map((node, i) => (
            <li
              key={node.id}
              className={`${styles.result}${i === clampedActive ? ` ${styles.active}` : ""}`}
              onMouseDown={(e) => { e.preventDefault(); commit(i); }}
              onMouseEnter={() => { if (i !== clampedActive) moveTo(i); }}
            >
              <ResultContent node={node} detail={details.get(node.id)} />
            </li>
          ))}
        </ul>
      )}
    </SearchModalShell>
  );
}

import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { NodeKind } from "@/utils/tree-layout";
import type { SearchableNode } from "@/utils/mindmap-tree";
import { disambiguations } from "@/utils/search-disambiguation";
import { useInputCapture } from "@/hooks/use-input-capture";
import SearchModalShell from "@/components/SearchModalShell/SearchModalShell";
import styles from "./NodeSearchModal.module.css";

export type { SearchableNode };

interface Props {
  nodes: SearchableNode[];
  onSelect: (id: string) => void;
  /** `Alt+Enter` on the highlighted row: what `Enter` does to it in the views. The search stays open. */
  onCycle?: (id: string) => void;
  /** `Alt+E`: open its editor. Answers whether one opened, and then the search closes. */
  onEdit?: (id: string) => boolean;
  /** `Alt+S`: show it as a card over the search. */
  onShowCard?: (id: string) => void;
  /** Something is drawn over the search: when it goes, the search box takes the keyboard back. */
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
 * The highlighted row also takes `Alt+Enter` (cycle it), `Alt+E` (edit it) and `Alt+S` (its card).
 */
export default function NodeSearchModal({ nodes, onSelect, onCycle, onEdit, onShowCard, covered = false, onClose }: Props) {
  useInputCapture();
  const { t } = useTranslation(["common", "nodeKinds"]);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [held, setHeld] = useState<HeldRow | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!covered) inputRef.current?.focus();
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

  /** The `Alt` chords on the highlighted row; `false` when the event is none of them. */
  function handleRowChord(event: React.KeyboardEvent): boolean {
    if (!isAltOnly(event)) return false;
    const isChord = event.key === "Enter" || event.code === "KeyE" || event.code === "KeyS";
    if (!isChord) return false;
    event.preventDefault();
    const node = results[clampedActive];
    if (node === undefined) return true;
    if (event.key === "Enter") { setHeld({ node, index: clampedActive }); onCycle?.(node.id); return true; }
    if (event.code === "KeyS") { onShowCard?.(node.id); return true; }
    if (onEdit?.(node.id) === true) onClose();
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
    >
      {hasQuery && results.length === 0 && <div className={styles.empty}>{t("common:noResults")}</div>}
      {hasQuery && results.length > 0 && (
        <ul className={styles.results}>
          {results.map((node, i) => {
            const detail = details.get(node.id);
            return (
              <li
                key={node.id}
                className={`${styles.result}${i === clampedActive ? ` ${styles.active}` : ""}`}
                onMouseDown={(e) => { e.preventDefault(); commit(i); }}
                onMouseEnter={() => { if (i !== clampedActive) moveTo(i); }}
              >
                <span className={styles.label}>
                  <span className={styles.title}>{node.title}</span>
                  {detail !== undefined && detail !== "" && <span className={styles.parentPath}>({detail})</span>}
                </span>
                <span className={styles.kind}>{t(`nodeKinds:${node.kind}`)}</span>
              </li>
            );
          })}
        </ul>
      )}
    </SearchModalShell>
  );
}

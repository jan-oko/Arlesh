import { useEffect, useId, useState, type KeyboardEvent, type PointerEvent } from "react";
import { flushSync } from "react-dom";
import { useTranslation } from "react-i18next";
import { useRowDrag } from "@/hooks/use-row-drag";
import { useSavedTabLines } from "@/hooks/use-saved-tab-lines";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import { isWaiting, useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import SavedTabRow from "./SavedTabRow";
import styles from "./SavedTabs.module.css";

interface Props {
  onRename: (rowId: string) => void;
}

/**
 * The search field and the saved list. The keyboard's highlight starts on the first row and only
 * the keyboard moves it; Enter opens the highlighted one and a click the one clicked.
 */
export default function SavedTabsList({ onRename }: Props) {
  const { t } = useTranslation("savedTabs");
  const rows = useSavedTabsStore((s) => s.rows);
  const writes = useSavedTabsStore((s) => s.writes);
  const lineOf = useSavedTabLines();
  const { open, remove, move } = useSavedTabActions();
  const [query, setQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const [expanded, setExpanded] = useState<string | null>(null);
  const listId = useId();
  const drag = useRowDrag({
    ids: () => (useSavedTabsStore.getState().rows ?? []).map((row) => row.id),
    boundsOf: () => ({ first: 0, last: (useSavedTabsStore.getState().rows?.length ?? 1) - 1 }),
    drop: (id, from, to) => void move(id, from, to),
  });

  const needle = query.trim().toLocaleLowerCase();
  const matches = (rows ?? [])
    .map((row) => ({ row, line: lineOf(row) }))
    .filter(({ row, line }) => `${row.name} ${line.text}`.toLocaleLowerCase().includes(needle));
  const at = Math.min(highlight, Math.max(0, matches.length - 1));
  const optionId = (rowId: string) => `${listId}-${rowId}`;
  const highlighted = matches[at]?.row.id;

  useEffect(() => {
    if (highlighted === undefined) return;
    document.getElementById(optionId(highlighted))?.scrollIntoView?.({ block: "nearest" });
  });

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setHighlight(Math.max(0, Math.min(matches.length - 1, at + step)));
      return;
    }
    if (event.key === "Enter" && highlighted !== undefined) {
      event.preventDefault();
      open(highlighted);
    }
  }

  function gripOf(rowId: string, index: number) {
    return {
      onDragStart: (event: PointerEvent<HTMLElement>) => {
        // The rows are measured as they are carried: all of one height.
        flushSync(() => setExpanded(null));
        drag.start(rowId, event);
      },
      onStep: (delta: 1 | -1) => void move(rowId, index, index + delta),
    };
  }

  const nothing = rows === null
    ? t("loading")
    : rows.length === 0 ? t("empty") : matches.length === 0 ? t("noMatch") : null;

  return (
    <div className={styles.listArea}>
      <input
        autoFocus
        className={styles.field}
        type="text"
        dir="auto"
        value={query}
        placeholder={t("search")}
        aria-label={t("search")}
        aria-controls={listId}
        aria-activedescendant={highlighted === undefined ? undefined : optionId(highlighted)}
        onChange={(event) => { setQuery(event.target.value); setHighlight(0); }}
        onKeyDown={onKeyDown}
      />
      {nothing === null ? (
        <ul id={listId} className={styles.rows} aria-label={t("title")} data-drag-scroller="">
          {matches.map(({ row, line }, index) => (
            <SavedTabRow
              key={row.id}
              row={row}
              grip={needle === "" ? gripOf(row.id, index) : undefined}
              drag={drag.row(index)}
              line={line}
              optionId={optionId(row.id)}
              highlighted={row.id === highlighted}
              waiting={isWaiting(writes, row.id)}
              expanded={expanded === row.id}
              onOpen={() => open(row.id)}
              onToggleMore={() => setExpanded(expanded === row.id ? null : row.id)}
              onOpenInNew={() => open(row.id, true)}
              onRename={() => onRename(row.id)}
              onRemove={() => { setExpanded(null); void remove(row.id); }}
            />
          ))}
        </ul>
      ) : (
        <p id={listId} className={styles.nothing}>{nothing}</p>
      )}
    </div>
  );
}

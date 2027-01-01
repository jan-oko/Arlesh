import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { NodeKind } from "@/utils/tree-layout";
import { countPasteRefusals, pasteRefusalKey, PASTE_REFUSAL } from "@/utils/paste-refusal";
import type { PasteRefusal, PasteRefusalCount } from "@/utils/paste-refusal";

/**
 * Everything a paste or a drag left behind, as the one message it toasts: a sentence per reason,
 * or `""` when nothing was left. `parentKind` is the kind of the node they were aimed at.
 */
export function useRefusalSentences(): (refusals: readonly PasteRefusal[], parentKind: NodeKind) => string {
  const { t } = useTranslation(["warnings", "nodeKinds"]);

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
  const sentence = useCallback(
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

  return useCallback(
    (refusals: readonly PasteRefusal[], parentKind: NodeKind): string =>
      countPasteRefusals(refusals).map((line) => sentence(line, parentKind)).join(" "),
    [sentence],
  );
}

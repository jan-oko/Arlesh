import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";
import { isKeptOutOfFlow, validParentKinds } from "@/utils/node-meta";
import type { TypedChildKind } from "@/utils/node-meta";
import { countPasteRefusals, intoFlowKey, pasteRefusalKey, PASTE_REFUSAL } from "@/utils/paste-refusal";
import type { PasteRefusal, PasteRefusalCount } from "@/utils/paste-refusal";

/** The node a paste, a drag or a create was aimed at, as far as a refusal names it. */
export type RefusalTarget = Pick<MindmapNode, "kind" | "title">;

/**
 * Everything a paste or a drag left behind, as the one message it toasts: a sentence per reason,
 * or `""` when nothing was left. `target` is the node they were aimed at, and
 * `operation` whether they were being moved or copied there.
 */
export function useRefusalSentences(): (
  refusals: readonly PasteRefusal[],
  target: RefusalTarget,
  operation: "move" | "copy",
) => string {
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
    (line: PasteRefusalCount, target: RefusalTarget, isCopy: boolean): string => {
      if (line.reason === PASTE_REFUSAL.INTO_FLOW) {
        return t(intoFlowKey(target.kind, isCopy), { count: line.count, title: target.title });
      }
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
        parent: t(`nodeKinds:${target.kind}`),
        parents: line.validParents.map((kind) => t(`nodeKinds:${kind}`)).join(", "),
      });
    },
    [t],
  );

  return useCallback(
    (refusals: readonly PasteRefusal[], target: RefusalTarget, operation: "move" | "copy"): string =>
      countPasteRefusals(refusals).map((line) => sentence(line, target, operation === "copy")).join(" "),
    [sentence],
  );
}

/**
 * Why a named kind can't be created under `target`, by the parenting rule: `childKind` is what was
 * asked for, `storedKind` what it would have been stored as.
 */
export function useTypedChildRefusal(): (
  childKind: TypedChildKind | NodeKind,
  storedKind: NodeKind,
  target: RefusalTarget,
) => string {
  const { t } = useTranslation(["warnings", "nodeKinds"]);

  return useCallback(
    (childKind, storedKind, target) => {
      const child = t(`nodeKinds:${childKind}`);
      if (isKeptOutOfFlow(storedKind, target.kind)) {
        const key = target.kind === "flow" ? "warnings:typedChildRefusedOnFlow" : "warnings:typedChildRefusedInsideFlow";
        return t(key, { child, title: target.title });
      }
      return t("warnings:typedChildRefused", {
        child,
        parent: t(`nodeKinds:${target.kind}`),
        parents: validParentKinds(storedKind).map((kind) => t(`nodeKinds:${kind}`)).join(", "),
      });
    },
    [t],
  );
}

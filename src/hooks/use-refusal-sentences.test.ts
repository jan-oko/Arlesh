import { renderHook } from "@testing-library/react";
import { describe, it, expect } from "vitest";
import i18n from "@/i18n";
import { useRefusalSentences, useTypedChildRefusal } from "@/hooks/use-refusal-sentences";
import { PASTE_REFUSAL } from "@/utils/paste-refusal";
import type { PasteRefusal } from "@/utils/paste-refusal";
import { isValidDropTarget, validParentKinds } from "@/utils/node-meta";
import { ALL_NODE_KINDS } from "@/utils/tree-layout";
import type { NodeKind } from "@/utils/tree-layout";

function sentences() {
  void i18n.changeLanguage("en");
  return renderHook(() => ({ skipped: useRefusalSentences(), typed: useTypedChildRefusal() })).result.current;
}

function here(child: NodeKind): PasteRefusal {
  return { reason: PASTE_REFUSAL.HERE, child, validParents: validParentKinds(child) };
}

const INTO_FLOW: PasteRefusal = { reason: PASTE_REFUSAL.INTO_FLOW };

/** Whether `sentence` refuses something under a label it also lists as allowed. */
function contradicts(sentence: string): boolean {
  const parts = /under (.+?) — only under (.+?)\./.exec(sentence);
  if (parts === null) return false;
  const [, parent, parents] = parts;
  return parent !== undefined && parents !== undefined && parents.split(", ").includes(parent);
}

const REFUSED_PAIRS = ALL_NODE_KINDS.flatMap((child) =>
  ALL_NODE_KINDS.filter((parent) => !isValidDropTarget(child, parent)).map((parent) => [child, parent] as const));

describe("refusal sentences", () => {
  // The whole class: a flow item's kinds wear the labels real nodes do, so a list of allowed
  // parents can name the very label the sentence has just refused.
  it("never refuses a kind under a label it also lists as allowed", () => {
    const { typed } = sentences();
    const { skipped } = sentences();
    const bad = REFUSED_PAIRS.flatMap(([child, parent]) => {
      const target = { kind: parent, title: "test" };
      const refusal = child !== "aspect" && !isFlowItem(child) && isFlow(parent) ? INTO_FLOW : here(child);
      // A flow item is only ever created inside a Flow: elsewhere its chord makes an ordinary node.
      const created = isFlowItem(child) && !isFlow(parent) ? [] : [typed(child, child, target)];
      return [skipped([refusal], target, "move"), ...created]
        .filter(contradicts)
        .map((sentence) => `${child} under ${parent}: ${sentence}`);
    });
    expect(bad).toEqual([]);
  });

  const ITEM_TARGET = { kind: "flow_task", title: "test" } as const;
  const FLOW_TARGET = { kind: "flow", title: "test" } as const;

  it.each([
    [ITEM_TARGET, "move", 1, "“test” is inside a Flow, which holds only its own items, so 1 node wasn't moved."],
    [ITEM_TARGET, "move", 4, "“test” is inside a Flow, which holds only its own items, so 4 nodes weren't moved."],
    [ITEM_TARGET, "copy", 1, "“test” is inside a Flow, which holds only its own items, so 1 node wasn't copied."],
    [ITEM_TARGET, "copy", 4, "“test” is inside a Flow, which holds only its own items, so 4 nodes weren't copied."],
    [FLOW_TARGET, "move", 2, "“test” is a Flow, which holds only its own items, so 2 nodes weren't moved."],
    [FLOW_TARGET, "copy", 2, "“test” is a Flow, which holds only its own items, so 2 nodes weren't copied."],
  ] as const)("says in one sentence why ordinary nodes stayed out of a Flow (%o, %s, %i)", (target, operation, count, sentence) => {
    const refusals = Array.from({ length: count }, () => INTO_FLOW);
    expect(sentences().skipped(refusals, target, operation)).toBe(sentence);
  });

  it("says why a named kind can't be created inside a Flow", () => {
    expect(sentences().typed("info", "info", ITEM_TARGET))
      .toBe("“test” is inside a Flow, which holds only its own items, so no Info can be added there.");
    expect(sentences().typed("domain", "domain", FLOW_TARGET))
      .toBe("“test” is a Flow, which holds only its own items, so no Domain can be added there.");
  });

  it("keeps the usual sentence for a refusal between ordinary nodes", () => {
    expect(sentences().typed("project", "project", { kind: "task", title: "test" }))
      .toBe("Project can't sit under Task — only under Aspect, Project.");
  });
});

function isFlow(kind: NodeKind): boolean {
  return kind === "flow" || isFlowItem(kind);
}

function isFlowItem(kind: NodeKind): boolean {
  return kind.startsWith("flow_");
}

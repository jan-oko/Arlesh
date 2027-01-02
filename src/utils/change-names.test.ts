import { describe, expect, it } from "vitest";
import i18n from "@/i18n";
import corpus from "../../conformance/change-names.json";
import { changeLabel, changeText, COUNTED_CHANGES, SINGLE_CHANGES } from "./change-names";

const namespaces = ["stuck", "undo"] as const;
const t = i18n.getFixedT(null, namespaces);
const named: Record<string, string> = { ...COUNTED_CHANGES, ...SINGLE_CHANGES };

describe("change names", () => {
  it.each(corpus)("names %s", (name) => {
    const key = named[name];
    expect(key, `name ${name} in src/utils/change-names.ts`).toBeDefined();
    expect(i18n.exists(key ?? "", { count: 2 }), `${key} has no words`).toBe(true);
  });

  it("names nothing the backend does not send", () => {
    expect(Object.keys(named).filter((name) => !corpus.includes(name))).toEqual([]);
  });

  it("counts a paste as the undo does", () => {
    expect(changeText(t, changeLabel(t, "paste", 1, null))).toBe("Paste 1 node");
  });

  it("names a single write with its node's title", () => {
    expect(changeText(t, changeLabel(t, "update_task", 1, "Order food"))).toBe("Edit a task: Order food");
  });

  it("has a line for a kind it does not know", () => {
    expect(changeText(t, changeLabel(t, "brand_new", 1, null))).toBe("A change");
  });
});

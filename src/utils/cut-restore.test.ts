import { beforeEach, describe, expect, it } from "vitest";
import { forgetCutPaste, rememberCutPaste, restoreDroppedCut } from "./cut-restore";
import { CLIPBOARD_OP, useClipboardStore } from "@/stores/use-clipboard-store";
import type { Clipboard } from "@/stores/use-clipboard-store";

const CUT: Clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-a1", "goal-b2"] };

const held = () => useClipboardStore.getState().clipboard;

describe("restoreDroppedCut", () => {
  beforeEach(() => {
    forgetCutPaste();
    useClipboardStore.getState().setClipboard(null);
  });

  it("puts the cut back when the server did not make its paste", () => {
    rememberCutPaste(CUT);
    restoreDroppedCut(["b2"]);
    expect(held()).toEqual(CUT);
  });

  it("leaves the clipboard alone when the writes lost were others", () => {
    rememberCutPaste(CUT);
    restoreDroppedCut(["c3"]);
    expect(held()).toBeNull();
  });

  it("does not replace what was cut or copied since", () => {
    const since: Clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["task-z"] };
    rememberCutPaste(CUT);
    useClipboardStore.getState().setClipboard(since);
    restoreDroppedCut(["a1"]);
    expect(held()).toEqual(since);
  });
});

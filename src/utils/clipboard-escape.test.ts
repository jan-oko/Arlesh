import { beforeEach, describe, expect, it, vi } from "vitest";
import { clearingClipboardFirst } from "./clipboard-escape";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import type { Binding } from "./hotkeys/chord";

interface Context { selected: boolean; deselect: () => void }

const [escape] = clearingClipboardFirst<Context>([{
  id: "test.deselect", section: "mindmap", chord: { code: "Escape" }, labelKey: "deselect",
  when: (c) => c.selected,
  run: (c) => c.deselect(),
}]);
if (escape === undefined) throw new Error("no binding");
const binding: Binding<Context> = escape;

const context = (selected: boolean) => ({ selected, deselect: vi.fn() });
const cut = () => useClipboardStore.setState({ clipboard: { operation: "cut", nodeIds: ["a"] } });

beforeEach(() => {
  document.body.innerHTML = "";
  useClipboardStore.setState({ clipboard: null });
});

describe("Escape with a cut pending", () => {
  it("cancels the cut first and deselects on the next press", () => {
    cut();
    const c = context(true);
    binding.run(c);
    expect(useClipboardStore.getState().clipboard).toBeNull();
    expect(c.deselect).not.toHaveBeenCalled();
    binding.run(c);
    expect(c.deselect).toHaveBeenCalled();
  });

  it("cancels the cut with nothing selected", () => {
    cut();
    expect(binding.when?.(context(false))).toBe(true);
  });

  it("leaves the press to an open menu or popover", () => {
    cut();
    document.body.innerHTML = '<div role="menu"></div>';
    const c = context(true);
    binding.run(c);
    expect(useClipboardStore.getState().clipboard).not.toBeNull();
    expect(c.deselect).not.toHaveBeenCalled();
  });

  it("clears a copy first too, and deselects on the next press", () => {
    useClipboardStore.setState({ clipboard: { operation: "copy", nodeIds: ["a"] } });
    expect(binding.when?.(context(false))).toBe(true);
    const c = context(true);
    binding.run(c);
    expect(useClipboardStore.getState().clipboard).toBeNull();
    expect(c.deselect).not.toHaveBeenCalled();
    binding.run(c);
    expect(c.deselect).toHaveBeenCalled();
  });

  it("changes nothing with an empty clipboard", () => {
    expect(binding.when?.(context(false))).toBe(false);
  });
});

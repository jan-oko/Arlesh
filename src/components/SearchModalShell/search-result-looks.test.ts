import { readFileSync } from "node:fs";
import { describe, it, expect } from "vitest";

// Read as files: a CSS module imported into a test comes back as a class-name proxy.
const read = (path: string): string => readFileSync(path, "utf8");
const shell = read("src/components/SearchModalShell/SearchModalShell.module.css");
const touchList = read("src/components/NodeSearchModal/TouchResultList.module.css");
const nodeSearch = read("src/components/NodeSearchModal/NodeSearchModal.module.css");
const filterSearch = read("src/components/FilterSearchModal/FilterSearchModal.module.css");

const HOVER_QUERY = "@media (hover: hover) {";

/** `css` without its `@media (hover: hover)` blocks. */
function withoutHoverBlocks(css: string): string {
  return css.replace(/@media \(hover: hover\) \{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, "");
}

describe("a search result under the mouse, and under the keyboard's highlight", () => {
  const lists: Array<[string, string, string, string]> = [
    ["desktop rows", shell, ".result:hover", ".active:hover"],
    ["touch-layout rows", touchList, ".row:hover", ".lit:hover"],
  ];

  for (const [name, css, hovered, highlightedAndHovered] of lists) {
    it(`${name}: hovers only where there is a mouse, more faintly than the highlight`, () => {
      expect(css).toContain(HOVER_QUERY);
      expect(withoutHoverBlocks(css)).not.toMatch(new RegExp(`\\${hovered}\\b`));
      expect(css).toContain("color-mix(in srgb, var(--surface-hover) 50%, transparent)");
    });

    it(`${name}: a highlighted row that is hovered keeps the highlight's look`, () => {
      expect(css.indexOf(highlightedAndHovered)).toBeGreaterThan(css.indexOf(hovered));
    });
  }

  it("marks the highlight with an accent bar in both searches", () => {
    for (const css of [nodeSearch, filterSearch]) {
      expect(css).toContain("box-shadow: inset 3px 0 0 var(--accent)");
    }
  });
});

import { readFileSync } from "node:fs";
import { describe, it, expect } from "vitest";

// Read as files: a CSS module imported into a test comes back as a class-name proxy.
const read = (path: string): string => readFileSync(path, "utf8");
const shared = read("src/styles/option-looks.module.css");
const tokens = read("src/styles/tokens.css");
const shell = read("src/components/SearchModalShell/SearchModalShell.module.css");
const touchList = read("src/components/NodeSearchModal/TouchResultList.module.css");
const inlineSearch = read("src/components/FilterPopover/FilterPopover.module.css");
const select = read("src/components/Select/Select.module.css");
const savedTabs = read("src/components/SavedTabs/SavedTabs.module.css");
const createMenu = read("src/components/StepsView/StepCreateMenu.module.css");

const composes = (name: string): string => `composes: ${name} from "@/styles/option-looks.module.css"`;

/** The body of the first rule in `css` whose selector is exactly `.name`. */
function rule(css: string, name: string): string {
  const match = new RegExp(`\\n\\.${name} \\{([^}]*)\\}`).exec(`\n${css}`);
  if (match?.[1] === undefined) throw new Error(`no .${name} rule`);
  return match[1];
}

describe("an option under the mouse, and under the keyboard's highlight", () => {
  it("hovers only where there is a mouse, with the quieter wash", () => {
    expect(shared).toMatch(/@media \(hover: hover\) \{\s*\.pointed:hover \{\s*background: var\(--surface-hover-quiet\);/);
    expect(tokens).toContain("--surface-hover-quiet: color-mix(in srgb, var(--surface-hover) 50%, transparent)");
  });

  it("gives the highlight the full wash and an accent bar, over its own hover", () => {
    expect(shared).toMatch(
      /\.highlighted\.highlighted,\n\.highlighted\.highlighted:hover \{\s*background: var\(--surface-hover\);\s*box-shadow: inset 3px 0 0 var\(--accent\);/,
    );
  });

  const lists: Array<[string, string, string, string]> = [
    ["the searches and the dependency picker", shell, "result", "active"],
    ["Select", select, "option", "optionHighlighted"],
    ["the saved tabs", savedTabs, "row", "highlighted"],
    ["the Step's create menu", createMenu, "item", "itemHighlighted"],
  ];

  for (const [list, css, option, highlighted] of lists) {
    it(`${list}: takes both looks from the shared module`, () => {
      expect(rule(css, option)).toContain(composes("pointed"));
      expect(rule(css, highlighted)).toContain(composes("highlighted"));
    });
  }

  it("the Filter menu's searches: the same hover, and their highlight holds under the pointer", () => {
    expect(rule(inlineSearch, "menuItem")).toContain(composes("pointed"));
    expect(inlineSearch).not.toContain(".menuItem:hover");
    expect(inlineSearch).toContain(".menuItemActive.menuItemActive,\n.menuItemActive.menuItemActive:hover {");
  });

  it("the touch layout's rows: hover only with a mouse, and the lit row holds under it", () => {
    expect(touchList).toMatch(/@media \(hover: hover\) \{\s*\.row\.row:hover \{/);
    expect(touchList).toContain(".row.row:hover {");
    expect(touchList.indexOf(".lit.lit:hover")).toBeGreaterThan(touchList.indexOf(".row.row:hover"));
  });
});

import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useCutoutClearance } from "@/hooks/use-cutout-clearance";
import { useViewStore } from "@/stores/use-view-store";
import type { View } from "@/stores/use-view-store";
import ActionIcon from "@/components/ActionIcon/ActionIcon";
import { VIEW_NAV } from "@/utils/touch/view-nav";
import styles from "./BottomNav.module.css";

/** The views in the order the bottom navigation draws them (`docs/spec/touch.md`). */
const NAV_ORDER: readonly View[] = ["zen", "list", "plan", "steps", "mindmap"];

/** The phone layout's view switcher, in place of the top bar's dropdown. */
export default function BottomNav() {
  const { t } = useTranslation("touch");
  const view = useViewStore((s) => s.view);
  const setView = useViewStore((s) => s.setView);
  const ref = useRef<HTMLElement>(null);
  useCutoutClearance(ref);
  return (
    <nav ref={ref} className={styles.nav} aria-label={t("bottomNavLabel")} data-tab-swipe="">
      {NAV_ORDER.map((target) => (
        <button
          key={target}
          type="button"
          className={`${styles.item} ${target === view ? styles.current : ""}`}
          aria-current={target === view ? "page" : undefined}
          onClick={() => setView(target)}
        >
          <span className={styles.glyph}><ActionIcon name={VIEW_NAV[target].icon} size={22} /></span>
          {t(VIEW_NAV[target].labelKey)}
        </button>
      ))}
    </nav>
  );
}

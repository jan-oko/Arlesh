import { useEffect, useRef } from "react";
import ActionBar from "@/components/ActionBar/ActionBar";
import BottomNav from "@/components/BottomNav/BottomNav";
import { useTabSlide } from "@/hooks/use-tab-slide";
import { useTabSwipe } from "@/hooks/use-tab-swipe";
import { useTabListStore } from "@/stores/use-tab-list-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import { tabDragOffset } from "@/utils/touch/gestures";
import styles from "./BottomChrome.module.css";

interface Props {
  showActionBar: boolean;
  showNav: boolean;
}

/** The CSS property the bottom chrome's height is published under, for what must clear it. */
const HEIGHT_PROPERTY = "--bottom-chrome-height";

/** The tab `delta` places from the open one, or nothing past either end. */
function neighbourTab(delta: 1 | -1) {
  const { tabs, activeTabId } = useTabsStore.getState();
  return tabs[tabs.findIndex((tab) => tab.id === activeTabId) + delta];
}

/**
 * What sits under the view in the phone layout: the action bar above the bottom navigation. It
 * publishes its own height as `--bottom-chrome-height`, so a toast rises above it rather than
 * covering it (`docs/spec/touch.md`), and takes the property back when it goes. A swipe on either
 * bar moves between the tabs, the tab canvas following it, or opens their list.
 */
export default function BottomChrome({ showActionBar, showNav }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const openTabList = useTabListStore((s) => s.open);
  const slide = useTabSlide();

  useTabSwipe(ref, {
    onDrag: (dx) => slide.follow(tabDragOffset(dx, neighbourTab(dx < 0 ? 1 : -1) !== undefined)),
    onDragCancel: slide.springBack,
    // Stops at the ends, unlike the keyboard's cycle.
    onStep: (delta) => {
      const next = neighbourTab(delta);
      if (next === undefined) {
        slide.springBack();
        return;
      }
      slide.slide(delta, () => useTabsStore.getState().activateTab(next.id));
    },
    onSwipeUp: openTabList,
  });

  useEffect(() => {
    const element = ref.current;
    const root = document.documentElement;
    if (element === null) return;
    const publish = () => root.style.setProperty(HEIGHT_PROPERTY, `${element.offsetHeight}px`);
    publish();
    if (typeof ResizeObserver === "undefined") return () => root.style.removeProperty(HEIGHT_PROPERTY);
    const observer = new ResizeObserver(publish);
    observer.observe(element);
    return () => {
      observer.disconnect();
      root.style.removeProperty(HEIGHT_PROPERTY);
    };
  }, []);

  return (
    <div ref={ref} className={styles.chrome}>
      {showActionBar && <ActionBar />}
      {showNav && <BottomNav />}
    </div>
  );
}

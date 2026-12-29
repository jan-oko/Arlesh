import { memo, useEffect, useLayoutEffect, useState } from "react";
import TabView from "@/components/TabView/TabView";
import { useNeighbourTabs, type CanvasTab } from "@/hooks/use-neighbour-tabs";
import { createPanel, PanelContext } from "@/stores/panel-context";
import { INERT_PANEL_ATTRIBUTE } from "@/utils/inert-panel";
import { prefersReducedMotion } from "@/utils/prefers-reduced-motion";
import styles from "./TabCanvas.module.css";

// A panel changing places must not render its view again.
const PanelView = memo(TabView);

/** One tab's view at its place on the canvas. Only the open one is in use. */
const TabPanel = memo(function TabPanel({ id, stores, offset }: CanvasTab) {
  const live = offset === 0;
  const [panel] = useState(() => createPanel(id, stores, live));
  // Every panel going out of use lets go (layout effects) before the one coming in takes over.
  useLayoutEffect(() => {
    if (!live) panel.inUse.setState({ live: false });
  }, [panel, live]);
  useEffect(() => {
    if (live) panel.inUse.setState({ live: true });
  }, [panel, live]);
  return (
    <div
      className={styles.panel}
      data-tab-offset={offset}
      data-tab-id={id}
      inert={!live}
      aria-hidden={live ? undefined : true}
      {...(live ? {} : { [INERT_PANEL_ATTRIBUTE]: "" })}
    >
      <PanelContext.Provider value={panel}>
        <PanelView />
      </PanelContext.Provider>
    </div>
  );
});

interface Props {
  /** Off in Full screen, where no swipe changes the tab. */
  swipeable: boolean;
}

/**
 * The phone layout's view area: the tabs side by side, as panels of one wide canvas, which a swipe
 * on the bottom bars moves (`use-tab-slide.ts`, `docs/spec/touch.md`). The open tab and its two
 * neighbours are all that is ever mounted. With reduced motion asked for nothing moves, so there
 * are no neighbours to draw.
 */
export default function TabCanvas({ swipeable }: Props) {
  const tabs = useNeighbourTabs(swipeable && !prefersReducedMotion());
  // In a fixed order: moving an element in the document loses its scroll positions.
  const ordered = [...tabs].sort((a, b) => (a.id < b.id ? -1 : 1));

  return (
    <div className={styles.canvas}>
      {/* What moves. `data-moving` is the swipe's own, set while it is off its resting place. */}
      <div className={styles.strip} data-tab-strip="">
        {ordered.map((tab) => <TabPanel key={tab.id} id={tab.id} stores={tab.stores} offset={tab.offset} />)}
      </div>
    </div>
  );
}

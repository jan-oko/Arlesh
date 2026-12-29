import { useRef } from "react";
import { useRowCutoutClearance } from "@/hooks/use-cutout-clearance";
import MindmapView from "@/components/MindmapView/MindmapView";
import ListView from "@/components/ListView/ListView";
import PlanView from "@/components/PlanView/PlanView";
import StepsView from "@/components/StepsView/StepsView";
import ZenView from "@/components/ZenView/ZenView";
import { useViewStore } from "@/stores/use-view-store";
import styles from "./TabView.module.css";

/** The view one tab is on: what sits between the bars, read from the tab's own stores. */
export default function TabView() {
  const view = useViewStore((s) => s.view);
  const viewsRef = useRef<HTMLDivElement>(null);
  useRowCutoutClearance(viewsRef, view);

  return (
    // Every view spans the screen, under a cutout and the side bars. The Mindmap canvas is panned
    // and needs nothing; in the others a row or card that the camera overlaps keeps its content
    // clear of it (`data-cutout-row`, `use-cutout-clearance.ts`).
    <div className={styles.views}>
      {view === "mindmap" && <MindmapView />}
      {view !== "mindmap" && (
        <div ref={viewsRef} className={styles.views}>
          {view === "list" && <ListView />}
          {view === "plan" && <PlanView />}
          {view === "steps" && <StepsView />}
          {view === "zen" && <ZenView />}
        </div>
      )}
    </div>
  );
}

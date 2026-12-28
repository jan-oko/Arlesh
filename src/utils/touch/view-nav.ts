import type { ActionIconName } from "@/components/ActionIcon/ActionIcon";
import type { TouchLabelKey } from "@/stores/use-command-surface-store";
import type { View } from "@/stores/use-view-store";

/** How the touch layout names and draws each view: the bottom navigation and the tab list. */
export const VIEW_NAV: Readonly<Record<View, { labelKey: TouchLabelKey; icon: ActionIconName }>> = {
  zen: { labelKey: "navZen", icon: "viewZen" },
  list: { labelKey: "navList", icon: "viewList" },
  plan: { labelKey: "navPlan", icon: "viewPlan" },
  steps: { labelKey: "navSteps", icon: "viewSteps" },
  mindmap: { labelKey: "navMap", icon: "viewMap" },
};

import type { TouchLabelKey } from "@/stores/use-command-surface-store";

/**
 * The touch gestures, in one list (`docs/spec/touch.md`). Two things read it: the cheat sheet,
 * which shows these instead of the keyboard's shortcuts on a touch-only device, and
 * `gesture-list.test.ts`, which holds the spec's gesture table to the same rows, word for word. A
 * gesture added here therefore has to be written into `touch.md`, and the other way round.
 */
export type GestureScope = "all" | "mindmap" | "list" | "plan" | "steps" | "zen";

/** One gesture and what it does, as keys into the `touch` strings. */
export interface GestureEntry {
  id: string;
  scope: GestureScope;
  gestureKey: TouchLabelKey;
  doesKey: TouchLabelKey;
}

/** The scopes in the order the sheet draws them, with the key of each one's name. */
export const GESTURE_SCOPES: ReadonlyArray<{ scope: GestureScope; nameKey: TouchLabelKey }> = [
  { scope: "all", nameKey: "gestureScopeAll" },
  { scope: "mindmap", nameKey: "gestureScopeMindmap" },
  { scope: "list", nameKey: "gestureScopeList" },
  { scope: "plan", nameKey: "gestureScopePlan" },
  { scope: "steps", nameKey: "gestureScopeSteps" },
  { scope: "zen", nameKey: "gestureScopeZen" },
];

export const GESTURES: readonly GestureEntry[] = [
  { id: "tap", scope: "all", gestureKey: "gestureTap", doesKey: "gestureTapDoes" },
  { id: "statusIcon", scope: "all", gestureKey: "gestureStatusIcon", doesKey: "gestureStatusIconDoes" },
  { id: "doubleTap", scope: "all", gestureKey: "gestureDoubleTap", doesKey: "gestureDoubleTapDoes" },
  { id: "longPress", scope: "all", gestureKey: "gestureLongPress", doesKey: "gestureLongPressDoes" },
  { id: "flickUp", scope: "all", gestureKey: "gestureFlickUp", doesKey: "gestureFlickUpDoes" },
  { id: "swipeRight", scope: "all", gestureKey: "gestureSwipeRight", doesKey: "gestureSwipeRightDoes" },
  { id: "swipeLeft", scope: "all", gestureKey: "gestureSwipeLeft", doesKey: "gestureSwipeLeftDoes" },
  { id: "twoFingerSwipe", scope: "all", gestureKey: "gestureTwoFingerSwipe", doesKey: "gestureTwoFingerSwipeDoes" },
  { id: "twoFingerUp", scope: "all", gestureKey: "gestureTwoFingerUp", doesKey: "gestureTwoFingerUpDoes" },
  { id: "threeFingerTap", scope: "all", gestureKey: "gestureThreeFingerTap", doesKey: "gestureThreeFingerTapDoes" },
  { id: "childHold", scope: "all", gestureKey: "gestureChildHold", doesKey: "gestureChildHoldDoes" },
  { id: "squareTap", scope: "all", gestureKey: "gestureSquareTap", doesKey: "gestureSquareTapDoes" },
  { id: "squareLongPress", scope: "all", gestureKey: "gestureSquareLongPress", doesKey: "gestureSquareLongPressDoes" },
  { id: "tabSwipe", scope: "all", gestureKey: "gestureTabSwipe", doesKey: "gestureTabSwipeDoes" },
  { id: "tabSwipeUp", scope: "all", gestureKey: "gestureTabSwipeUp", doesKey: "gestureTabSwipeUpDoes" },
  { id: "tabHold", scope: "all", gestureKey: "gestureTabHold", doesKey: "gestureTabHoldDoes" },
  { id: "tabDrag", scope: "all", gestureKey: "gestureTabDrag", doesKey: "gestureTabDragDoes" },
  { id: "searchHold", scope: "all", gestureKey: "gestureSearchHold", doesKey: "gestureSearchHoldDoes" },
  { id: "searchSwipeRight", scope: "all", gestureKey: "gestureSearchSwipeRight", doesKey: "gestureSearchSwipeRightDoes" },
  { id: "searchSwipeLeft", scope: "all", gestureKey: "gestureSearchSwipeLeft", doesKey: "gestureSearchSwipeLeftDoes" },
  { id: "mindmapEnter", scope: "mindmap", gestureKey: "gestureMindmapEnter", doesKey: "gestureMindmapEnterDoes" },
  { id: "mindmapPan", scope: "mindmap", gestureKey: "gestureMindmapPan", doesKey: "gestureMindmapPanDoes" },
  { id: "mindmapMove", scope: "mindmap", gestureKey: "gestureMindmapMove", doesKey: "gestureMindmapMoveDoes" },
  { id: "mindmapDot", scope: "mindmap", gestureKey: "gestureMindmapDot", doesKey: "gestureMindmapDotDoes" },
  { id: "mindmapPinch", scope: "mindmap", gestureKey: "gestureMindmapPinch", doesKey: "gestureMindmapPinchDoes" },
  { id: "listLeaf", scope: "list", gestureKey: "gestureListLeaf", doesKey: "gestureListLeafDoes" },
  { id: "listParent", scope: "list", gestureKey: "gestureListParent", doesKey: "gestureListParentDoes" },
  { id: "planMove", scope: "plan", gestureKey: "gesturePlanMove", doesKey: "gesturePlanMoveDoes" },
  { id: "planUnplan", scope: "plan", gestureKey: "gesturePlanUnplan", doesKey: "gesturePlanUnplanDoes" },
  { id: "planDrag", scope: "plan", gestureKey: "gesturePlanDrag", doesKey: "gesturePlanDragDoes" },
  { id: "planEnter", scope: "plan", gestureKey: "gesturePlanEnter", doesKey: "gesturePlanEnterDoes" },
  { id: "stepsEnter", scope: "steps", gestureKey: "gestureStepsEnter", doesKey: "gestureStepsEnterDoes" },
  { id: "stepsPinch", scope: "steps", gestureKey: "gestureStepsPinch", doesKey: "gestureStepsPinchDoes" },
  { id: "zenOpen", scope: "zen", gestureKey: "gestureZenOpen", doesKey: "gestureZenOpenDoes" },
];

/** The gestures of one scope, in the list's order. */
export function gesturesOf(scope: GestureScope): GestureEntry[] {
  return GESTURES.filter((gesture) => gesture.scope === scope);
}

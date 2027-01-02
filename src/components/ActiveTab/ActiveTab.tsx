import { useEffect } from "react";
import TabView from "@/components/TabView/TabView";
import TabCanvas from "@/components/TabCanvas/TabCanvas";
import TopBar from "@/components/TopBar/TopBar";
import PhoneTopBar from "@/components/PhoneTopBar/PhoneTopBar";
import TopBarSquare from "@/components/PhoneTopBar/TopBarSquare";
import ClipboardPrune from "@/components/ClipboardChip/ClipboardPrune";
import BottomChrome from "@/components/BottomChrome/BottomChrome";
import TabListSheet from "@/components/PhoneTabs/TabListSheet";
import CommandPalette from "@/components/CommandPalette/CommandPalette";
import { useViewStore } from "@/stores/use-view-store";
import { useFullscreenStore } from "@/stores/use-fullscreen-store";
import { usePaletteStore } from "@/stores/use-palette-store";
import { useTabListStore } from "@/stores/use-tab-list-store";
import { useSelectModeStore } from "@/stores/use-select-mode-store";
import { useGlobalHotkeys } from "@/hooks/use-global-hotkeys";
import { useTabTitle } from "@/hooks/use-tab-title";
import { useTouchLayout } from "@/hooks/use-media-query";
import { useTwoFingerPreset } from "@/hooks/use-two-finger-preset";

/**
 * Everything one tab shows: its top bar and whichever view it is on — and, in the phone layout or
 * on a touch-only device, the action bar and the bottom navigation beneath it (`docs/spec/touch.md`).
 *
 * It renders under that tab's store provider, so every hook below it — the top bar's filters, the
 * view's subtree root, the selection — reads the tab it belongs to and nothing else. That is the
 * whole of what makes two tabs independent, and it is why the view-level bindings declared here
 * act on the active tab without knowing that tabs exist.
 */
export default function ActiveTab() {
  const view = useViewStore((s) => s.view);
  const isFullscreen = useFullscreenStore((s) => s.isFullscreen);
  const isTouchLayout = useTouchLayout();
  const paletteOpen = usePaletteStore((s) => s.isOpen);
  const tabListOpen = useTabListStore((s) => s.isOpen);

  useTabTitle();
  useGlobalHotkeys();
  useTwoFingerPreset();
  // No switching in full screen: a list left open would still be there.
  useEffect(() => {
    if (isFullscreen) useTabListStore.getState().close();
  }, [isFullscreen]);
  // The palette's Select mode builds one view's selection; another view starts with taps that select.
  useEffect(() => () => useSelectModeStore.getState().stop(), [view]);

  return (
    <>
      {!isFullscreen && (isTouchLayout ? <PhoneTopBar /> : <TopBar />)}
      {isFullscreen && <ClipboardPrune />}
      {/* The phone's tabs lie side by side and a swipe on the bottom bars moves between them; the
          desktop has the one view. */}
      {isTouchLayout ? <TabCanvas swipeable={!isFullscreen} /> : <TabView />}
      {/* Full screen hides these too, leaving only the hot square in the bottom-right corner (tap:
          Open, long-press: the palette) and the three-finger tap, which toggles it back off. */}
      {isTouchLayout && (isFullscreen
        ? <TopBarSquare corner />
        : <BottomChrome showActionBar showNav />)}
      {isTouchLayout && tabListOpen && <TabListSheet />}
      {paletteOpen && <CommandPalette showTabs={!isTouchLayout} />}
    </>
  );
}

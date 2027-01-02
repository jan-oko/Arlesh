import { useEffect, useState } from "react";
import "@/styles/tokens.css";
import TabStrip from "@/components/TabStrip/TabStrip";
import ActiveTab from "@/components/ActiveTab/ActiveTab";
import PlanClampPrompt from "@/components/PlanClampPrompt/PlanClampPrompt";
import ScopeClampPrompt from "@/components/ScopeClampPrompt/ScopeClampPrompt";
import HotkeysModal from "@/components/HotkeysModal/HotkeysModal";
import ServerBanner from "@/components/ServerBanner/ServerBanner";
import StuckStrip from "@/components/StuckStrip/StuckStrip";
import StuckDialog from "@/components/StuckDialog/StuckDialog";
import FirstRunChooser from "@/components/FirstRunChooser/FirstRunChooser";
import HelpView from "@/components/HelpView/HelpView";
import SettingsModal from "@/components/SettingsModal/SettingsModal";
import { runStandalone } from "@/api/client-mode";
import { useClientModeStore } from "@/stores/use-client-mode-store";
import { useClientModeSync } from "@/hooks/use-client-mode";
import { useReplicaToasts } from "@/hooks/use-replica-toasts";
import { useStuckChanges } from "@/hooks/use-stuck-changes";
import { useThemeStore } from "@/stores/use-theme-store";
import { useHelpStore } from "@/stores/use-help-store";
import { useHotkeysStore } from "@/stores/use-hotkeys-store";
import { useFullscreenStore } from "@/stores/use-fullscreen-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import { TabStoresContext } from "@/stores/tab-stores-context";
import { useHotkeys } from "@/hooks/use-hotkeys";
import { useTabCommands } from "@/hooks/use-tab-commands";
import { activeTabStores, useSystemBack } from "@/hooks/use-system-back";
import QuitConfirm from "@/components/QuitConfirm/QuitConfirm";
import PinnedTabConfirm from "@/components/PinnedTabConfirm/PinnedTabConfirm";
import SavedTabsLayer from "@/components/SavedTabs/SavedTabsLayer";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";
import { savedTabsAnchor } from "@/utils/saved-tabs-anchor";
import { usePushRegistration } from "@/hooks/use-push-registration";
import { useOpenNotifiedTask } from "@/hooks/use-open-notified-task";
import { useSystemBars } from "@/hooks/use-system-bars";
import { useCurrentScopes } from "@/hooks/use-current-scopes";
import { useSavedTabFollow } from "@/hooks/use-saved-tab-follow";
import { useCloseToTraySync } from "@/hooks/use-close-to-tray";
import { useHasTouch } from "@/hooks/use-media-query";
import { useThreeFingerTap } from "@/hooks/use-three-finger-tap";
import { useIsInputCaptured } from "@/hooks/use-input-capture";
import { useForgetClosedWindows, useTabInbox } from "@/hooks/use-window-session";
import { TAB_BINDINGS } from "@/utils/hotkeys/tab-bindings";
import styles from "./App.module.css";

export default function App() {
  const theme = useThemeStore((s) => s.theme);
  const hotkeysOpen = useHotkeysStore((s) => s.isOpen);
  const isFullscreen = useFullscreenStore((s) => s.isFullscreen);
  useSystemBars();
  const hasTouch = useHasTouch();
  const toggleFullscreen = useFullscreenStore((s) => s.toggle);
  // Three fingers tapping anywhere is full screen, in every view and over a sheet alike.
  useThreeFingerTap(toggleFullscreen, hasTouch);
  const helpOpen = useHelpStore((s) => s.isOpen);
  const closeHelp = useHelpStore((s) => s.close);
  const closeHotkeys = useHotkeysStore((s) => s.close);
  const tabs = useTabsStore((s) => s.tabs);
  const activeTabId = useTabsStore((s) => s.activeTabId);
  const {
    openTab, openWindow, closeTab, nextTab, previousTab, jumpToTab, tearOffTab,
  } = useTabCommands();
  // Only the tear-off consults this; everything else in the table stays live behind a modal.
  const isInputCaptured = useIsInputCaptured();

  useCloseToTraySync();
  // Standalone or Client, and how the server is doing — for the top bar and the banner.
  useClientModeSync();
  // Changes the Replica made and then had to take back: the server refused them, or was out of reach.
  useReplicaToasts();
  // A change stuck while saving: the warning, and what is said once it ends.
  useStuckChanges();
  // The phone's push token, kept registered with the server; a tapped notification opens its Task.
  usePushRegistration();
  useOpenNotifiedTask();
  // Android's back button; a no-op elsewhere.
  useSystemBack(activeTabStores);
  const firstRun = useClientModeStore((s) => s.status?.first_run === true);
  const answered = useClientModeStore((s) => s.answered);
  const toggleHotkeys = useHotkeysStore((s) => s.toggle);
  // A build with no Standalone mode (the phone) has no question to ask: it goes straight to
  // *Connect to a server*, and stays there until a server is chosen.
  const standaloneAvailable = useClientModeStore((s) => s.status?.standalone_available !== false);
  const [serverRequested, setServerSettings] = useState(false);
  const serverSettings = serverRequested || (firstRun && !standaloneAvailable);
  // Every window is the same thing, so this is all it takes to be one of several: accept a tab
  // another window hands over, and — in the first window only — forget the tabs of windows that
  // are no longer open.
  useTabInbox();
  useForgetClosedWindows();
  // A tab on "always the current week" moves on by itself when the week turns.
  useCurrentScopes();
  // A linked tab that still matches its Saved Tab follows it when another device updates it.
  useSavedTabFollow();

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const { saveOrUpdate } = useSavedTabActions();

  // Tab shortcuts are live behind a modal — unlike a view binding, opening or switching a tab is
  // never ambiguous about what it would act on. The tear-off is the one exception, and carries its
  // own guard rather than taking the whole table off; `tab-bindings.ts` says why.
  useHotkeys(
    TAB_BINDINGS,
    {
      isInputCaptured,
      onOpenTab: openTab,
      onOpenWindow: openWindow,
      onCloseTab: () => closeTab(),
      onTearOffTab: () => tearOffTab(activeTabId),
      onNextTab: nextTab,
      onPreviousTab: previousTab,
      onJumpToTab: jumpToTab,
      onSaveTab: () => saveOrUpdate(activeTabId, savedTabsAnchor()),
      onOpenSavedTabs: () => useSavedTabsUiStore.getState().show({ kind: "menu", at: savedTabsAnchor() }),
    },
    true,
  );

  const active = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];

  return (
    <div className={styles.shell}>
      {!isFullscreen && <TabStrip />}
      <ServerBanner />
      <StuckStrip />
      {active !== undefined && (
        <TabStoresContext.Provider value={active.stores}>
          <ActiveTab />
        </TabStoresContext.Provider>
      )}
      {/* Read once, as the sheet opens: the view chords are off while it holds the keyboard, so the
          view it opened over is the view it closes over. */}
      {hotkeysOpen && <HotkeysModal onClose={closeHotkeys} view={active?.stores.view.getState().view} />}
      {/* Help is a full view left like a modal: the tab stays mounted beneath it, so closing it
          returns to exactly where you were. */}
      {helpOpen && <HelpView onClose={closeHelp} />}
      {/* Any view's editor, drag or Plan writer may ask these, so they hang above them all. */}
      <PlanClampPrompt />
      <QuitConfirm />
      <PinnedTabConfirm />
      <SavedTabsLayer />
      <ScopeClampPrompt />
      <StuckDialog />
      {firstRun && !serverSettings && (
        <FirstRunChooser
          onStandalone={() => { answered(); void runStandalone(); }}
          onServer={() => setServerSettings(true)}
        />
      )}
      {serverSettings && (
        <SettingsModal
          initialPage="server"
          onClose={() => setServerSettings(false)}
          onOpenHotkeys={() => { setServerSettings(false); toggleHotkeys(); }}
        />
      )}
    </div>
  );
}

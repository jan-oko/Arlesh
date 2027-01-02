import { useTabsStore } from "@/stores/use-tabs-store";
import { useSavedTabsUiStore, type SurfaceAnchor } from "@/stores/use-saved-tabs-ui-store";
import CurrentTabActions from "./CurrentTabActions";
import SavedTabsList from "./SavedTabsList";

interface Props {
  at: SurfaceAnchor | null;
}

/** What the bookmark button and `Ctrl+B` open: the open tab's actions, then the saved list. */
export default function SavedTabsMenu({ at }: Props) {
  const active = useTabsStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId));
  const show = useSavedTabsUiStore((s) => s.show);
  const close = useSavedTabsUiStore((s) => s.close);

  return (
    <>
      {active !== undefined && (
        <CurrentTabActions
          tab={active}
          onSaveAs={() => show({ kind: "save", tabId: active.id, at, fromMenu: true })}
          onDone={() => close()}
        />
      )}
      <SavedTabsList onRename={(rowId) => show({ kind: "rename", rowId, at, fromMenu: true })} />
    </>
  );
}

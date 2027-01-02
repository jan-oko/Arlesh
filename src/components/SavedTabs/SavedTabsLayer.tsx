import { useEffect } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { useSavedTabsUiStore, type SavedSurface } from "@/stores/use-saved-tabs-ui-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import DeletedPlaceDialog from "./DeletedPlaceDialog";
import RenameSavedTabForm from "./RenameSavedTabForm";
import SavedTabNotice from "./SavedTabNotice";
import SavedTabsMenu from "./SavedTabsMenu";
import SavedTabsPopover from "./SavedTabsPopover";
import SaveTabForm from "./SaveTabForm";

/** Draws one surface, and goes back from it. */
function Surface({ surface }: { surface: SavedSurface }) {
  const { t } = useTranslation("savedTabs");
  const show = useSavedTabsUiStore((s) => s.show);
  const close = useSavedTabsUiStore((s) => s.close);
  const tab = useTabsStore((s) => s.tabs.find((candidate) => surface.kind === "save" && candidate.id === surface.tabId));
  const row = useSavedTabsStore((s) => s.rows?.find((candidate) => surface.kind === "rename" && candidate.id === surface.rowId));
  const subjectGone = (surface.kind === "save" && tab === undefined) || (surface.kind === "rename" && row === undefined);

  // The tab was closed, or the row removed, under its own form.
  useEffect(() => {
    if (subjectGone) close();
  }, [subjectGone, close]);

  function back() {
    if (surface.kind !== "menu" && surface.fromMenu) show({ kind: "menu", at: surface.at });
    else close();
  }

  const label = surface.kind === "menu" ? t("title") : surface.kind === "save" ? t("formSave") : t("formRename");

  return (
    <SavedTabsPopover label={label} at={surface.at} onBack={back} onClose={() => close()} onDismiss={() => close(false)}>
      {surface.kind === "menu" && <SavedTabsMenu at={surface.at} />}
      {surface.kind === "save" && tab !== undefined && (
        <SaveTabForm key={tab.id} tab={tab} onSaved={() => close()} onCancel={back} />
      )}
      {surface.kind === "rename" && row !== undefined && <RenameSavedTabForm key={row.id} row={row} onDone={back} />}
    </SavedTabsPopover>
  );
}

/**
 * Everything of the saved tabs that floats over the app, mounted once at the root, so that `Ctrl+D`
 * and `Ctrl+B` work with the strip hidden.
 */
export default function SavedTabsLayer() {
  const surface = useSavedTabsUiStore((s) => s.surface);
  return (
    <>
      {surface !== null && createPortal(<Surface surface={surface} />, document.body)}
      <DeletedPlaceDialog />
      <SavedTabNotice />
    </>
  );
}

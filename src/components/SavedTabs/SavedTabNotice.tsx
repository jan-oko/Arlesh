import StatusToast from "@/components/StatusToast/StatusToast";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";

/** The window's one saved-tab notice: a save under way, what it did, and its Undo. */
export default function SavedTabNotice() {
  const notice = useSavedTabsUiStore((s) => s.notice);
  const dismiss = useSavedTabsUiStore((s) => s.dismiss);
  if (notice === null) return null;
  const { key, message, action, waiting } = notice;
  return (
    <StatusToast
      key={key}
      message={message}
      onDismiss={() => dismiss(key)}
      {...(waiting === true ? { persistent: true } : {})}
      {...(action === undefined ? {} : { action: { label: action.label, run: () => { dismiss(key); action.run(); } } })}
    />
  );
}

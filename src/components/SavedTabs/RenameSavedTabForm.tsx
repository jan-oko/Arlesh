import { useTranslation } from "react-i18next";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import type { SavedTab } from "@/api/saved-tabs";
import NameForm from "./NameForm";

interface Props {
  row: SavedTab;
  onDone: () => void;
}

/** Renames a Saved Tab, and nothing else of it. */
export default function RenameSavedTabForm({ row, onDone }: Props) {
  const { t } = useTranslation("savedTabs");
  const { rename } = useSavedTabActions();
  return (
    <NameForm
      heading={t("formRename")}
      submitLabel={t("rename")}
      initial={row.name}
      onSubmit={(name) => { onDone(); void rename(row.id, name); }}
      onCancel={onDone}
    />
  );
}

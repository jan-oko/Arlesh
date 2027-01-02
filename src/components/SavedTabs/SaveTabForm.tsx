import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useScopeKeyLabel } from "@/hooks/use-scope-key-label";
import { useSavedTabActions, type ScopeChoice } from "@/hooks/use-saved-tabs";
import type { Tab } from "@/stores/use-tabs-store";
import { scopeChoiceFor } from "@/utils/saved-tab-setup";
import { tabLabel } from "@/utils/tab-label";
import NameForm from "./NameForm";
import styles from "./SavedTabs.module.css";

interface Props {
  tab: Tab;
  onSaved: () => void;
  onCancel: () => void;
}

/**
 * The save field: the tab's label filled in, and — when its scope is the current day, week, month
 * or season — whether to save "the current one" or that one.
 */
export default function SaveTabForm({ tab, onSaved, onCancel }: Props) {
  const { t } = useTranslation(["savedTabs", "filter", "common"]);
  const { save } = useSavedTabActions();
  const scopeLabel = useScopeKeyLabel();
  // Read once, as the field opens: the choice is about what was there then.
  const [filter] = useState(() => tab.stores.filter.getState().filter);
  const [now] = useState(() => new Date());
  const kind = filter.planScopeFollows ?? scopeChoiceFor(filter.planScope, now)?.scope;
  const offered = filter.planScope !== null && kind !== undefined;

  function submit(name: string, data: FormData) {
    const choice: ScopeChoice | null = offered ? (data.get("scope") === "fixed" ? "fixed" : "current") : null;
    onSaved();
    void save(tab.id, name, choice);
  }

  return (
    <NameForm
      heading={t("savedTabs:formSave")}
      submitLabel={t("savedTabs:save")}
      initial={tabLabel(tab, t("common:tabWholeTree"))}
      onSubmit={submit}
      onCancel={onCancel}
    >
      {offered && filter.planScope !== null && (
        <fieldset className={styles.choices}>
          <legend className={styles.secondary}>{t("savedTabs:scopeChoice")}</legend>
          <label className={styles.choice}>
            <input type="radio" name="scope" value="current" defaultChecked />
            {t(`filter:planScopeFollows.${kind}`)}
          </label>
          <label className={styles.choice}>
            <input type="radio" name="scope" value="fixed" />
            {t("savedTabs:only", { scope: scopeLabel(filter.planScope) })}
          </label>
        </fieldset>
      )}
    </NameForm>
  );
}

import { useTranslation } from "react-i18next";
import BottomSheet from "@/components/BottomSheet/BottomSheet";
import { useInputCapture } from "@/hooks/use-input-capture";
import { useTabCommands } from "@/hooks/use-tab-commands";
import { useTabDrag } from "@/hooks/use-tab-drag";
import { useTabRename } from "@/hooks/use-tab-rename";
import { useTabListStore } from "@/stores/use-tab-list-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import { tabLabel } from "@/utils/tab-label";
import { VIEW_NAV } from "@/utils/touch/view-nav";
import { presetInForce } from "@/utils/view-preset";
import TabGrip from "./TabGrip";
import TabListRow from "./TabListRow";
import styles from "./PhoneTabs.module.css";

/** Between the parts of a row's second line. */
const DETAIL_SEPARATOR = " · ";

/**
 * The touch layout's tab list (`docs/spec/touch.md`): every open tab, to switch to, close, rename or
 * drag into another order, and a new one. Android's back cancels a drag or a rename first and closes
 * the list second.
 */
export default function TabListSheet() {
  const { t } = useTranslation(["touch", "common", "listView"]);
  const tabs = useTabsStore((s) => s.tabs);
  const activeTabId = useTabsStore((s) => s.activeTabId);
  const activateTab = useTabsStore((s) => s.activateTab);
  const moveTab = useTabsStore((s) => s.moveTab);
  const drag = useTabDrag();
  const close = useTabListStore((s) => s.close);
  const { openTab, closeTab } = useTabCommands();
  const { editingId, start, commit, cancel } = useTabRename();
  useInputCapture(editingId !== null);

  const appName = t("common:appName");

  return (
    <BottomSheet
      title={t("touch:tabsTitle")}
      note={t("touch:tabsHint")}
      onClose={close}
      onEscape={drag.dragging ? drag.cancel : editingId === null ? close : cancel}
    >
      <ul className={styles.list}>
        {tabs.map((tab, index) => {
          // Read as the list is drawn: nothing changes a tab's view or preset from under a sheet.
          const { view } = tab.stores.view.getState();
          const preset = presetInForce(view, tab.stores.filter.getState().filter.statusMode, tab.stores.listFilter.getState().filter.preset);
          const root = tabLabel({ title: tab.title, customTitle: null }, appName);
          const detail = [
            tab.customTitle === null ? null : root,
            t(`touch:${VIEW_NAV[view].labelKey}`),
            t(`listView:preset.${preset}`),
          ].filter((part) => part !== null).join(DETAIL_SEPARATOR);
          return (
            <TabListRow
              key={tab.id}
              icon={VIEW_NAV[view].icon}
              label={tabLabel(tab, appName)}
              detail={detail}
              name={tab.customTitle ?? ""}
              root={root}
              current={tab.id === activeTabId}
              drag={drag.row(index)}
              {...(tabs.length > 1 ? { grip: (
                <TabGrip
                  label={tabLabel(tab, appName)}
                  onDragStart={(event) => drag.start(tab.id, event)}
                  onStep={(delta) => moveTab(index, index + delta)}
                />
              ) } : {})}
              editing={tab.id === editingId}
              onSwitch={() => { activateTab(tab.id); close(); }}
              {...(tabs.length > 1 ? { onClose: () => closeTab(tab.id) } : {})}
              onRename={() => start(tab.id)}
              onCommit={(name) => commit(tab.id, name)}
              onCancel={cancel}
            />
          );
        })}
      </ul>
      <button type="button" className={styles.add} onClick={() => { openTab(); close(); }}>
        {t("touch:tabsNew")}
      </button>
    </BottomSheet>
  );
}

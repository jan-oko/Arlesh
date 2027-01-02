import { Fragment } from "react";
import { flushSync } from "react-dom";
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
import TabHoldMenu from "./TabHoldMenu";
import TabListRow from "./TabListRow";
import styles from "./PhoneTabs.module.css";

/** Between the parts of a row's second line. */
const DETAIL_SEPARATOR = " · ";

/**
 * The touch layout's tab list (`docs/spec/touch.md`): every open tab, to switch to, close or drag
 * into another order, a menu from holding one, and a new one. Android's back cancels a drag, that
 * menu or a rename first and closes the list second.
 *
 * While the menu is open a tap anywhere else only closes it.
 */
export default function TabListSheet() {
  const { t } = useTranslation(["touch", "common", "listView"]);
  const tabs = useTabsStore((s) => s.tabs);
  const activeTabId = useTabsStore((s) => s.activeTabId);
  const activateTab = useTabsStore((s) => s.activateTab);
  const moveTab = useTabsStore((s) => s.moveTab);
  const setPinned = useTabsStore((s) => s.setPinned);
  const menuId = useTabListStore((s) => s.menuId);
  const toggleMenu = useTabListStore((s) => s.toggleMenu);
  const closeMenu = useTabListStore((s) => s.closeMenu);
  const drag = useTabDrag();
  const close = useTabListStore((s) => s.close);
  const { openTab, closeTab } = useTabCommands();
  const { editingId, start, commit, cancel } = useTabRename();
  useInputCapture(editingId !== null);

  const appName = t("common:appName");

  /** `action`, unless the menu is open: then the tap is spent closing it. */
  const elsewhere = (action: () => void) => () => (menuId === null ? action() : closeMenu());
  /** A menu entry: the menu closes and `action` runs, in the tap itself. */
  const fromMenu = (action: () => void) => () => { closeMenu(); action(); };

  function back() {
    if (drag.dragging) drag.cancel();
    else if (menuId !== null) closeMenu();
    else if (editingId !== null) cancel();
    else close();
  }

  return (
    <BottomSheet
      title={t("touch:tabsTitle")}
      note={t("touch:tabsHint")}
      onClose={close}
      onEscape={back}
      onBackdrop={elsewhere(close)}
      onBlankTap={closeMenu}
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
          const label = tabLabel(tab, appName);
          return (
            <Fragment key={tab.id}>
              <TabListRow
                icon={VIEW_NAV[view].icon}
                label={label}
                detail={detail}
                name={tab.customTitle ?? ""}
                root={root}
                current={tab.id === activeTabId}
                pinned={tab.pinned}
                afterPinned={!tab.pinned && tabs[index - 1]?.pinned === true}
                drag={drag.row(index)}
                {...(tabs.length > 1 ? { grip: (
                  <TabGrip
                    label={label}
                    onDragStart={(event) => {
                      // Closed before the drag measures the list.
                      flushSync(closeMenu);
                      drag.start(tab.id, event);
                    }}
                    onStep={(delta) => moveTab(index, index + delta)}
                  />
                ) } : {})}
                editing={tab.id === editingId}
                onSwitch={elsewhere(() => { activateTab(tab.id); close(); })}
                {...(tabs.length > 1 && !tab.pinned ? { onClose: elsewhere(() => closeTab(tab.id)) } : {})}
                onHold={() => toggleMenu(tab.id)}
                onCommit={(name) => commit(tab.id, name)}
                onCancel={cancel}
              />
              {menuId === tab.id && (
                <TabHoldMenu
                  label={label}
                  pinned={tab.pinned}
                  onRename={fromMenu(() => start(tab.id))}
                  onTogglePin={fromMenu(() => setPinned(tab.id, !tab.pinned))}
                  {...(tabs.length > 1 ? { onCloseTab: fromMenu(() => closeTab(tab.id)) } : {})}
                />
              )}
            </Fragment>
          );
        })}
      </ul>
      <button type="button" className={styles.add} onClick={elsewhere(() => { openTab(); close(); })}>
        {t("touch:tabsNew")}
      </button>
    </BottomSheet>
  );
}

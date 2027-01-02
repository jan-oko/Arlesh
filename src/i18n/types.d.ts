import type en_common from "./locales/en/common.json";
import type en_contextMenu from "./locales/en/contextMenu.json";
import type en_editor from "./locales/en/editor.json";
import type en_nodeKinds from "./locales/en/nodeKinds.json";
import type en_status from "./locales/en/status.json";
import type en_warnings from "./locales/en/warnings.json";
import type en_scopes from "./locales/en/scopes.json";
import type en_filter from "./locales/en/filter.json";
import type en_statusIcons from "./locales/en/statusIcons.json";
import type en_listView from "./locales/en/listView.json";
import type en_hotkeys from "./locales/en/hotkeys.json";
import type en_touch from "./locales/en/touch.json";
import type en_undo from "./locales/en/undo.json";
import type en_habits from "./locales/en/habits.json";
import type en_planView from "./locales/en/planView.json";
import type en_expectation from "./locales/en/expectation.json";
import type en_stepsView from "./locales/en/stepsView.json";
import type en_settings from "./locales/en/settings.json";
import type en_zenView from "./locales/en/zenView.json";
import type en_help from "./locales/en/help.json";
import type en_server from "./locales/en/server.json";
import type en_stuck from "./locales/en/stuck.json";
import type en_savedTabs from "./locales/en/savedTabs.json";

declare module "i18next" {
  interface CustomTypeOptions {
    defaultNS: "common";
    resources: {
      common: typeof en_common;
      stuck: typeof en_stuck;
      savedTabs: typeof en_savedTabs;
      contextMenu: typeof en_contextMenu;
      editor: typeof en_editor;
      nodeKinds: typeof en_nodeKinds;
      status: typeof en_status;
      warnings: typeof en_warnings;
      scopes: typeof en_scopes;
      filter: typeof en_filter;
      statusIcons: typeof en_statusIcons;
      listView: typeof en_listView;
      hotkeys: typeof en_hotkeys;
      touch: typeof en_touch;
      undo: typeof en_undo;
      habits: typeof en_habits;
      planView: typeof en_planView;
      expectation: typeof en_expectation;
      stepsView: typeof en_stepsView;
      settings: typeof en_settings;
      zenView: typeof en_zenView;
      help: typeof en_help;
      server: typeof en_server;
    };
  }
}

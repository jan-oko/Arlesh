import { useTranslation } from "react-i18next";
import Switch from "@/components/Switch/Switch";
import ResultStaysSetting from "@/components/SettingsModal/ResultStaysSetting";
import SnoozeSetting from "@/components/SettingsModal/SnoozeSetting";
import { useDesktopResultStays } from "@/hooks/use-desktop-result-stays";
import { useDesktopSnoozeMinutes } from "@/hooks/use-desktop-snooze-minutes";
import { useNotificationSwitches } from "@/hooks/use-notification-switches";
import { usePhoneResultStays } from "@/hooks/use-phone-result-stays";
import { usePhoneSnoozeMinutes } from "@/hooks/use-phone-snooze-minutes";
import { usePushSettings } from "@/hooks/use-push-settings";
import { useClientModeStore } from "@/stores/use-client-mode-store";
import { isAndroid } from "@/utils/platform";
import styles from "./SettingsModal.module.css";

/** The channels, in the order Android lists them. Ids match the server's. */
const CHANNELS = ["agent_question", "task_overdue", "task_generated", "capacity_locked", "capacity_cleared"] as const;

/**
 * Settings → Notifications: which events the device is told of. On the phone (Client mode on
 * Android) each event is an Android notification channel, switched in the system's own settings, so
 * this page says what they are, asks for the permission and links there. On the desktop, in either
 * mode, each event is a switch kept on this device.
 */
export default function NotificationsPage() {
  const { t } = useTranslation("server");
  const mode = useClientModeStore((s) => s.status?.mode);
  if (!isAndroid()) return <DesktopNotifications />;
  if (mode !== "client") {
    return <div className={styles.page}><p className={styles.note}>{t("notifications.notAvailable")}</p></div>;
  }
  return <PhoneNotifications />;
}

function DesktopNotifications() {
  const { t } = useTranslation("server");
  const { switches, error, toggle } = useNotificationSwitches();
  const stays = useDesktopResultStays();
  const snooze = useDesktopSnoozeMinutes();

  return (
    <div className={styles.page}>
      <p className={styles.note}>{t("notifications.desktopIntro")}</p>
      {error !== null && <p role="alert" className={styles.note}>{error}</p>}
      {switches === null ? (
        <p className={styles.note}>{t("notifications.loading")}</p>
      ) : (
        switches.map(({ channel, enabled }) => (
          <Switch
            key={channel}
            checked={enabled}
            onChange={() => { toggle(channel, !enabled); }}
            label={t(`notifications.channel.${channel}`)}
          />
        ))
      )}
      {stays.error !== null && <p role="alert" className={styles.note}>{stays.error}</p>}
      <ResultStaysSetting seconds={stays.seconds} onChange={stays.change} />
      {snooze.error !== null && <p role="alert" className={styles.note}>{snooze.error}</p>}
      <SnoozeSetting label={t("notifications.askLaterWait")} minutes={snooze.minutes} onChange={snooze.change} />
      <p className={styles.note}>{t("notifications.desktopClick")}</p>
    </div>
  );
}

function PhoneNotifications() {
  const { t } = useTranslation("server");
  const { status, error, requestPermission, openSystemSettings } = usePushSettings();
  const stays = usePhoneResultStays();
  const snooze = usePhoneSnoozeMinutes();

  return (
    <div className={styles.page}>
      <p className={styles.note}>{t("notifications.intro")}</p>
      {error !== null && <p role="alert" className={styles.note}>{error}</p>}
      {status === "loading" && <p className={styles.note}>{t("notifications.loading")}</p>}
      {status === "unsupported" && <p className={styles.note}>{t("notifications.unsupported")}</p>}
      {status === "serverOff" && <p className={styles.note}>{t("notifications.serverOff")}</p>}
      {status === "blocked" && (
        <>
          <p className={styles.note}>{t("notifications.blocked")}</p>
          <button className={styles.button} type="button" onClick={requestPermission}>
            {t("notifications.allow")}
          </button>
        </>
      )}
      {status === "ready" && (
        <>
          <ul>
            {CHANNELS.map((channel) => <li key={channel}>{t(`notifications.channel.${channel}`)}</li>)}
          </ul>
          <p className={styles.note}>{t("notifications.switches")}</p>
        </>
      )}
      {(status === "ready" || status === "blocked") && (
        <>
          <ResultStaysSetting seconds={stays.seconds} onChange={stays.change} />
          <SnoozeSetting minutes={snooze.minutes} onChange={snooze.change} />
          <button className={styles.button} type="button" onClick={openSystemSettings}>
            {t("notifications.openSettings")}
          </button>
        </>
      )}
    </div>
  );
}

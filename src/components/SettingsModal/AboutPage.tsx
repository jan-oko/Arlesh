import { useTranslation } from "react-i18next";
import logo from "@/assets/logo.svg";
import { useAppVersion } from "@/hooks/use-app-version";
import styles from "./AboutPage.module.css";

/** The full logo, and the version of the app installed on this device. */
export default function AboutPage() {
  const { t } = useTranslation("settings");
  const version = useAppVersion();

  return (
    <div className={styles.about}>
      <img className={styles.logo} src={logo} alt={t("about.logoAlt")} />
      {version !== null && <p className={styles.version}>{t("about.version", { version })}</p>}
    </div>
  );
}

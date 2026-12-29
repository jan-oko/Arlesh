import { useEffect } from "react";
import styles from "./PhoneTabs.module.css";

/** How long a swipe's pill names the tab it went to. */
export const PEEK_MS = 1000;

interface Props {
  label: string;
  onDone: () => void;
}

/** The pill above the bottom bars naming the tab a swipe went to. Key it by the tab to restart it. */
export default function TabPeek({ label, onDone }: Props) {
  useEffect(() => {
    const timer = setTimeout(onDone, PEEK_MS);
    return () => clearTimeout(timer);
  }, [onDone]);
  return <div className={styles.peek} role="status" dir="auto" data-tab-peek="">{label}</div>;
}

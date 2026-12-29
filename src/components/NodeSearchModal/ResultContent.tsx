import { useTranslation } from "react-i18next";
import type { SearchableNode } from "@/utils/mindmap-tree";
import styles from "./NodeSearchModal.module.css";

interface Props {
  node: SearchableNode;
  /** The part of its path that tells it from another of the same title; empty for none needed. */
  detail: string | undefined;
}

/** What one result says: its title, the path that disambiguates it and its kind. */
export default function ResultContent({ node, detail }: Props) {
  const { t } = useTranslation("nodeKinds");
  return (
    <>
      <span className={styles.label}>
        <span className={styles.title}>{node.title}</span>
        {detail !== undefined && detail !== "" && <span className={styles.parentPath}>({detail})</span>}
      </span>
      <span className={styles.kind}>{t(node.kind)}</span>
    </>
  );
}

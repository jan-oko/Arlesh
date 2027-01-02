import { useTranslation } from "react-i18next";
import type { ChangeLabel } from "@/utils/change-names";

interface Props {
  label: ChangeLabel;
}

/** A change in words. The title is the user's own, so it keeps its own direction. */
export default function StuckLabel({ label }: Props) {
  const { t } = useTranslation("stuck");
  if (label.title === null) return <>{label.action}</>;
  return (
    <>
      {t("titled", { change: label.action })} <bdi dir="auto">{label.title}</bdi>
    </>
  );
}

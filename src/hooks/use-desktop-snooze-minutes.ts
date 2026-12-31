import { useCallback, useEffect, useState } from "react";
import { notificationSnoozeMinutes, setNotificationSnoozeMinutes } from "@/api/notifications";
import { getErrorMessage } from "@/api/errors";

/** This desktop's snooze time for **Ask later**; `null` until read, and where there is no button. */
export function useDesktopSnoozeMinutes() {
  const [minutes, setMinutes] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    notificationSnoozeMinutes()
      .then(setMinutes)
      .catch((err: unknown) => { setError(getErrorMessage(err)); });
  }, []);

  const change = useCallback((next: number) => {
    setNotificationSnoozeMinutes(next)
      .then(() => {
        setError(null);
        setMinutes(next);
      })
      .catch((err: unknown) => { setError(getErrorMessage(err)); });
  }, []);

  return { minutes, error, change };
}

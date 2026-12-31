import { useCallback, useEffect, useState } from "react";
import { notificationResultSeconds, setNotificationResultSeconds } from "@/api/notifications";
import { getErrorMessage } from "@/api/errors";

/** How long a result stays on this desktop; `null` until read, and where there are no buttons. */
export function useDesktopResultStays() {
  const [seconds, setSeconds] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    notificationResultSeconds()
      .then(setSeconds)
      .catch((err: unknown) => { setError(getErrorMessage(err)); });
  }, []);

  const change = useCallback((next: number) => {
    setNotificationResultSeconds(next)
      .then(() => {
        setError(null);
        setSeconds(next);
      })
      .catch((err: unknown) => { setError(getErrorMessage(err)); });
  }, []);

  return { seconds, error, change };
}

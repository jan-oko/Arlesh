import { useCallback, useState } from "react";
import { pushBridge } from "@/api/push";

/** The phone's snooze time, held by the Android side, which reads it with the app closed. */
export function usePhoneSnoozeMinutes() {
  const [minutes, setMinutes] = useState(() => pushBridge()?.snoozeMinutes() ?? null);

  const change = useCallback((next: number) => {
    pushBridge()?.setSnoozeMinutes(next);
    setMinutes(next);
  }, []);

  return { minutes, change };
}

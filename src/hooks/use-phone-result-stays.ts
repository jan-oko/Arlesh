import { useCallback, useState } from "react";
import { pushBridge } from "@/api/push";

/** How long a result stays on the phone, held by the Android side, which reads it with the app closed. */
export function usePhoneResultStays() {
  const [seconds, setSeconds] = useState(() => pushBridge()?.resultSeconds() ?? null);

  const change = useCallback((next: number) => {
    pushBridge()?.setResultSeconds(next);
    setSeconds(next);
  }, []);

  return { seconds, change };
}

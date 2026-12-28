import { useEffect, useState } from "react";
import { fetchAppVersion } from "@/api/app-version";

const LOG_PREFIX = "[arlesh]";

/**
 * The installed app's version, or `null` while it is being read and when it cannot be. A failure is
 * logged; there is nothing to show in its place that would not be a guess.
 */
export function useAppVersion(): string | null {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    let isMounted = true;
    fetchAppVersion()
      .then((read) => {
        if (isMounted) setVersion(read);
      })
      .catch((error: unknown) => {
        console.warn(`${LOG_PREFIX} could not read the app's version:`, error);
      });
    return () => {
      isMounted = false;
    };
  }, []);

  return version;
}

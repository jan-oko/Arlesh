import { getVersion } from "@tauri-apps/api/app";

/**
 * The version of the app installed on this device, as Tauri reports it (`tauri.conf.json`'s, which
 * is also Android's version name). In Client mode it is still this app's, not the server's.
 * Rejects where there is no Tauri runtime, such as a plain browser.
 */
export async function fetchAppVersion(): Promise<string> {
  return getVersion();
}

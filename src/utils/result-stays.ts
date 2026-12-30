/** How long a notification's result may stay, in seconds; `PushLook.kt` holds the same range. */
export const MIN_RESULT_SECONDS = 1;
export const MAX_RESULT_SECONDS = 30;

export function clampResultSeconds(seconds: number): number {
  return Math.min(MAX_RESULT_SECONDS, Math.max(MIN_RESULT_SECONDS, seconds));
}

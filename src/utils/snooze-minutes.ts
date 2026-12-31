/**
 * The snooze time, in minutes: how long a swiped "In progress" notification, or **Ask later**,
 * waits. `PushLook.kt` and the core's `push::rules::snooze` hold the same range.
 */
export const MIN_SNOOZE_MINUTES = 5;
export const MAX_SNOOZE_MINUTES = 1440;

export function clampSnoozeMinutes(minutes: number): number {
  return Math.min(MAX_SNOOZE_MINUTES, Math.max(MIN_SNOOZE_MINUTES, minutes));
}

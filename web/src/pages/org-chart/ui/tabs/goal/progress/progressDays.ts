/** The periods the org's progress offers, in days. */
export const PROGRESS_DAYS = [7, 14, 30] as const
export type ProgressDays = (typeof PROGRESS_DAYS)[number]

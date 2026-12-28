/** From this long after the entry before it, an entry says when it was written. */
const PAUSE_MS = 60 * 60 * 1000

/** Whether an entry was written after a pause, or is the first one shown. Where a time cannot be read the pause is not known, and the entry says its own time. */
export const isAfterPause = (at: string, before: string | undefined): boolean => before === undefined || !(Date.parse(at) - Date.parse(before) < PAUSE_MS)

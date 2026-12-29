const two = (n: number): string => String(n).padStart(2, '0')

/** The day the deadline of a new target starts on: the last day of the month three months after `now`, in the viewer's own calendar. The owner can change it. */
export function startDayOf(now: Date): string {
  // Day 0 of a month is the last day of the month before it.
  const end = new Date(now.getFullYear(), now.getMonth() + 4, 0)
  return `${end.getFullYear()}-${two(end.getMonth() + 1)}-${two(end.getDate())}`
}

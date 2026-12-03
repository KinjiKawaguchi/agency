/** The one form of a time on the wire (docs/protocol.md): RFC 3339, in UTC, ending in `Z`. */
const WIRE_TIME = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z$/

/**
 * The moment a time the node gave is, in milliseconds. A time is only the wire form, with a date that exists: anything else
 * (`Date.parse` reads "1", "9999", a local time, an offset, and rolls 02-30 to 03-02) is none, as it is for the desktop.
 */
export function instantOf(iso: string): number | undefined {
  if (!WIRE_TIME.test(iso)) return undefined
  const moment = Date.parse(iso)
  if (Number.isNaN(moment)) return undefined
  // A date that does not exist is rolled to the next (02-30 is 03-02); written back, it is not the string it was read from.
  return new Date(moment).toISOString().slice(0, 19) === iso.slice(0, 19) ? moment : undefined
}

/** Newest first, and a time that cannot be read after every one that can: never first, and never taken for now. Two that cannot be read stay as they were. */
export function compareNewestFirst(first: string, second: string): number {
  const a = instantOf(first)
  const b = instantOf(second)
  if (a === undefined || b === undefined) return a === b ? 0 : a === undefined ? 1 : -1
  return b - a
}

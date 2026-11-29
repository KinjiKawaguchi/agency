/** What the node says of a team whose numbers it is still reading from GitHub (docs/protocol.md, "Evaluation"): nothing is wrong, and it answers once it has read. */
export const STILL_READING = 'the numbers are still being read from GitHub; ask again in a moment'

/** Whether the node lists a team as still being read, which is not a failure of the team. */
export const isStillReading = (reason: string): boolean => reason === STILL_READING

/** How soon the conversation is asked for again while the owner waits for a reply. */
export const AWAITING_MS = 3_000

/** How often it is asked for when nothing is awaited. */
export const QUIET_MS = 15_000

/** How soon the page asks again: soon while a reply is awaited, and less often when quiet. Until the first read there is no answer, and it is quiet. */
export const readInterval = (isAwaitingReply: boolean | undefined): number => (isAwaitingReply === true ? AWAITING_MS : QUIET_MS)

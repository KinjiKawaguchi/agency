// "Send again" on a message the node holds as expired or refused: its words go back into the box of that conversation as a new message to write, to read and send.
// Nothing is kept, and the message the node holds stays as it is, as the record of what happened. The box is another component than the row, so the row says it here.

export interface WriteAgain {
  org: string
  team: string
  talkWith: string
  text: string
}

const listeners = new Set<(again: WriteAgain) => void>()

/** The row asks for its words to go back into the box of its conversation. */
export const writeAgain = (again: WriteAgain): void => listeners.forEach((listener) => listener(again))

/** The box listens for it; the returned function stops listening. */
export function onWriteAgain(listener: (again: WriteAgain) => void): () => void {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

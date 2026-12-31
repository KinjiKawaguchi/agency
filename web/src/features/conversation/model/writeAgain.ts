// "Send again" on a message the node holds as expired or refused: its words go back into the box of that conversation as a new message to write, to read and send.
// Nothing is kept, and the message the node holds stays as it is, as the record of what happened. The box is another component than the row, so the row says it here.

export interface WriteAgain {
  org: string
  team: string
  talkWith: string
  text: string
}

/** Says whether it took the words: a box takes only those of its own conversation. */
type Listener = (again: WriteAgain) => boolean

const listeners = new Set<Listener>()

/** The asks that no box has taken yet. */
const waiting = new Set<() => void>()

/**
 * The row asks for its words to go back into the box of its conversation. Whether a box took them: the box loads on demand, so there may be none yet, or none at all when its file did not
 * come, and whoever would drop the words after this keeps them then.
 */
export const writeAgain = (again: WriteAgain): boolean => [...listeners].map((listener) => listener(again)).includes(true)

/**
 * Gives the words to the box of their conversation: at once, or as soon as that box is there. `onTaken` is called when it has them. The returned function takes back an ask that still waits.
 */
export function writeAgainOnceThere(again: WriteAgain, onTaken: () => void): () => void {
  const ask = (): void => {
    if (!writeAgain(again)) return
    waiting.delete(ask)
    onTaken()
  }
  waiting.add(ask)
  ask()
  return () => void waiting.delete(ask)
}

/** The box listens for it, and is given at once what waits for it; the returned function stops listening. */
export function onWriteAgain(listener: Listener): () => void {
  listeners.add(listener)
  for (const ask of [...waiting]) ask()
  return () => void listeners.delete(listener)
}

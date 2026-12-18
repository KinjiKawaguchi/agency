/** The abort of every voice on the page that may be listening. Kept apart from the recognition, so that a page that only stops voices does not load it. */
const voices = new Set<() => void>()

/** Counts `abort` among the voices that `stopListening` stops; returns what takes it out again. */
export function holdVoice(abort: () => void): () => void {
  voices.add(abort)
  return () => voices.delete(abort)
}

/** Stops every voice on the page at once and drops what is not finished: a send pressed anywhere (a button, a key) sends the words in the field, never words heard after. */
export function stopListening(): void {
  for (const abort of [...voices]) abort()
}

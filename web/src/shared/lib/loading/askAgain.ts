/** How long to wait before each further try, in ms. The second is the longer one, past a network that changes twice within about a second. */
const WAITS_MS = [400, 1400]

const pass = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

/**
 * Asks for files, and again by itself where they do not come: a browser drops every file on its way when the machine's network changes, and a moment later they can be had.
 * It ends with the failure of the last try, or as soon as a wait is over and nobody wants the files any more.
 */
export async function askAgain<Loaded>(load: () => Promise<Loaded>, isWanted: () => boolean = () => true): Promise<Loaded> {
  for (const wait of WAITS_MS) {
    try {
      return await load()
    } catch (reason) {
      await pass(wait)
      if (!isWanted()) throw reason
    }
  }
  return load()
}

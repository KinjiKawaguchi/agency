/**
 * A load that is asked for once: whoever asks while the files come, or after, gets the one load. The build tool waits for a page's styles only in the call that
 * asks for them first, so a second call of `import()` could draw the page before they are there. A load that failed is forgotten, so that the next asks again.
 */
export function loadOnce<Loaded>(load: () => Promise<Loaded>): () => Promise<Loaded> {
  let asked: Promise<Loaded> | undefined
  return () => {
    asked ??= load().catch((reason: unknown) => {
      asked = undefined
      throw reason
    })
    return asked
  }
}

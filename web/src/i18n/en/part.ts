/** The heading of a part of a page. */
export const part = {
  /** The name of the ⓘ after the title, which tells what the part means. */
  about: (title: string) => `About “${title}”`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    part: typeof part
  }
}

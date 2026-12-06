// The sentence that says a team could not be read, wherever that team is shown (`shared/TeamFailed`).

export const overview = {
  loadFailed: (reason: string) => `Could not load this team: ${reason}`,
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    overview: typeof overview
  }
}

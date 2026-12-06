// Why a piece of work is blocked, wherever blocked work is said.

export const people = {
  blockedReasons: {
    needsDecision: 'Needs a decision',
    external: 'Waiting on an outside party',
    waitingOnPrevious: 'Waiting on earlier work',
    timeOrEquipment: 'Waiting on time or equipment',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    people: typeof people
  }
}

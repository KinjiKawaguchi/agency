// The line about the nodes that have not taken the organization's newest changes, and the list behind it.

export const nodesBehind = {
  one: (node: string, since: string) => `${node} has been behind on the organization’s changes since ${since}`,
  /** For a home node of an earlier release, which does not say since when. */
  oneNoTime: (node: string) => `${node} is behind on the organization’s changes`,
  many: (count: number) => `${count} nodes are behind on the organization’s changes`,
  since: (when: string) => `since ${when}`,
  why: (held: number, newest: number) => `It has the changes up to #${held} of the change history. The newest is #${newest}.`,
  untilOne: 'Until it catches up, its teams run by the older members and permissions.',
  until: 'Until they catch up, their teams run by the older members and permissions.',
  about: 'About the nodes',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    nodesBehind: typeof nodesBehind
  }
}

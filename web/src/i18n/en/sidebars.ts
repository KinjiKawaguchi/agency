// The words of the edge that makes a sidebar wider or narrower. The sidebar's name is said in them.
export const sidebars = {
  width: (name: string) => `Width of ${name}`,
  /** What the edge says it takes, as its title: of a sidebar that stays, and of one that can be hidden. */
  keys: 'Drag, or use the arrow keys, to change the width.',
  keysAndHide: 'Drag, or use the arrow keys, to change the width. Enter hides it.',
  names: {
    inbox: 'the list',
    units: 'the tree of units',
    drawer: 'the comments',
    talk: 'Talk',
  },
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    sidebars: typeof sidebars
  }
}

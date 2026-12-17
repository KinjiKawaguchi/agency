// The words of the sidebars' own controls: the button that hides one or shows it again, and the edge that makes it wider or narrower. Each sidebar's name is said in them.
export const sidebars = {
  hide: (name: string) => `Hide ${name}`,
  show: (name: string) => `Show ${name}`,
  width: (name: string) => `Width of ${name}`,
  /** What the edge says it takes, as its title. */
  keys: 'Drag, or use the arrow keys, to change the width. Enter hides it.',
  names: {
    inbox: 'the list',
    units: 'the tree of units',
    drawer: 'the thread and the comments',
    talk: 'Talk',
  },
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    sidebars: typeof sidebars
  }
}

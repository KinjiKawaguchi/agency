// An open request with a page (docs/glossary.md, "Place", "Page's recommendation"): the page takes the main area, and its header holds the thread, the comments on the page's places and the box to
// decide. What the page recommends is told as the page's, apart from the app's own controls, and decides nothing. Loaded with the page's layout, which only a request with a page loads.
export const pagePlaces = {
  tools: 'The thread, the comments on the page and the decision',
  thread: (count: number) => (count === 0 ? 'Thread' : `Thread (${count})`),
  comments: (count: number) => (count === 0 ? 'Comments on the page' : `Comments on the page (${count})`),
  close: 'Close',
  placeLabel: 'About a place of the page',
  wholeRequest: 'The whole request',
  pick: 'Pick a place in the page',
  stopPicking: 'Stop picking',
  picking: 'Press a place in the page. Escape in the page stops.',
  show: 'Show it in the page',
  none: 'No comment is about a place of the page yet. Choose a place when you write one.',
  notInPage: 'Not a place of the page as it is now',
  recommends: (author: string, option: string) => `${author}’s page recommends “${option}”. It decides nothing: only Decide here does, signed in this browser.`,
  recommendsMark: 'The page recommends',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    pagePlaces: typeof pagePlaces
  }
}

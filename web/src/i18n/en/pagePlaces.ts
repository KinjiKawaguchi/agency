// The comments of an open request, and what they say of the places of its page (docs/glossary.md, "Place", "Page's recommendation"). What the page recommends is told as the page's, apart from the app's own controls, and decides nothing. Loaded with the comments and the box to decide.
export const pagePlaces = {
  drawer: 'Comments',
  noComments: 'No comments yet',
  pin: (count: number, heading: string) => `${count === 1 ? '1 comment' : `${count} comments`} on “${heading}”`,
  commentLabel: 'Comment',
  quoteSelection: 'Comment on selection',
  removeQuote: 'Remove quote',
  commentCustody: 'Which devices can send comments',
  commentUnavailable: 'This browser cannot send comments.',
  /** Under the name of the field: who a comment reaches. The same sentence is in the name of the apps' field (`box.commentLabel`), where one field is for both. */
  commentReaches: (from: string) => `Sent without a decision, it reaches ${from} and waits for a reply.`,
  commentAbout: (heading: string) => `About “${heading}”`,
  dropPlace: 'Not about a place',
  /** This and `none` are drawn by the Android app, which lists the comments on the page apart (android/tools/inbox-words.mjs). */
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
  /** The page's recommendation told as a sentence: the Android box still tells it (android/tools/inbox-words.mjs); the web marks the option only. */
  recommends: (author: string, option: string) => `${author}’s page recommends “${option}”. It decides nothing: only Decide here does, signed in this browser.`,
  recommendsMark: 'The page recommends',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    pagePlaces: typeof pagePlaces
  }
}

// The words of an open request's own parts: the buttons of its head, and what its comments and its box to decide say beside the words the apps share (inbox.ts). Loaded by the files that read them.
export const openRequest = {
  /** What the buttons of the head are for. */
  tools: 'Comment and decide',
  /** The button that opens the comments, with how many there are: where a comment can be written, and where they can only be read. */
  addComment: (count: number) => (count === 0 ? 'Add a comment' : `Add a comment (${count})`),
  comments: (count: number) => (count === 0 ? 'Comments' : `Comments (${count})`),
  /** The buttons of the head over a request's page: the whole window for the request, and a comment by pressing the part it is about. */
  whole: 'Show this request in full screen',
  leaveWhole: 'Leave full screen',
  commentMode: 'Comment mode',
  commentModeIsOn: 'Press the part of the page your comment is about. Escape stops.',
  /** Of the button whose place holds a draft, while that place is closed. */
  draftWaits: 'What you chose or wrote here is not sent yet.',
  /** The mark of a field that has to be filled in. */
  required: 'Required',
  about: 'About deciding',
  /** The words a post is about, above its own. */
  quoted: (words: string) => `“${words}”`,
  showWords: 'Show these words in the request',
  /** The posts without the explanation, which is read beside them. */
  commentsLabel: 'Comments, newest first',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    openRequest: typeof openRequest
  }
}

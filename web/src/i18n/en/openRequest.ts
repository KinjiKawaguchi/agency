// The words of an open request's own parts: the buttons of its head and the lines under it. Loaded by the files that read them.
export const openRequest = {
  /** What the buttons of the head are for. */
  request: 'Request',
  openInInbox: 'Open in inbox',
  closeRequest: 'Close the request',
  waiting: 'Waiting for a reply',
  decided: (choice: string) => `Decided on “${choice}”`,
  replied: 'Replied',
  choose: 'Choose and decide',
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
  /** Under the head: whom the answer is given for, and why it came to the reader; and whose answer the request waits for. */
  insteadOf: (label: string) => `You answer for ${label}`,
  aboutInsteadOf: 'About answering for someone',
  whyInsteadOf: (label: string) => `${label} does not answer in Agency, so this came to you, who answers for them.`,
  waitsFor: (who: string) => `Waiting for ${who}’s reply`,
  waitsForOther: 'Waiting for another member’s reply',
  /** The words a post is about, above its own. */
  quoted: (words: string) => `“${words}”`,
  showWords: 'Show these words in the request',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    openRequest: typeof openRequest
  }
}

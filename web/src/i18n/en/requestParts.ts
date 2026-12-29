// The words of what is opened from the head of a request, beside those the apps share (inbox.ts): the menu to decide, the comments and the question before it is sent. They come with those parts.
export const requestParts = {
  /** What the keys do, behind an info beside the button. */
  about: 'About deciding',
  /** The author's own recommendation, in the mark beside an option. */
  recommended: 'Recommended',
  /** What the empty fields say: of the words sent with a decision, and of an answer. */
  note: 'Comment',
  answer: 'Reply',
  /** The posts with the explanation they began with, and without it, where it is read beside them. */
  thread: 'The explanation and the replies, oldest first',
  commentsLabel: 'Comments, oldest first',
  /** The empty field of a comment: who it goes to. */
  commentTo: (name: string) => `Comment to ${name}`,
  /** What is asked before a decision, an answer or a comment is signed and sent. */
  askDecide: (option: string) => `Decide on “${option}”?`,
  askReplyWith: (option: string) => `Reply with “${option}”?`,
  askSend: 'Send this?',
  isFinal: 'This cannot be undone.',
  aboutSending: 'About sending',
  howSent: 'This browser signs it and sends it to the team’s node. If you stop being asked, “Confirm before sending” in the settings turns it back on.',
  skip: 'Don’t ask next time',
  /** A decision made, opened: what was sent, and that it could not be. */
  decidedOn: (option: string) => `Decided on “${option}”`,
  replied: 'Replied',
  commented: 'Commented',
  notDecidedOn: (option: string) => `“${option}” could not be sent`,
  notSent: 'Your reply could not be sent',
  /** Where a new member is added, in the card of a change to the organization. */
  addedTo: 'Added to',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    requestParts: typeof requestParts
  }
}

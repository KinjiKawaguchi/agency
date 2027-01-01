// The words of going through the requests that wait one after another. Loaded with the screen that does it.
export const oneByOne = {
  title: 'One by one',
  close: 'Back to the inbox',
  progress: 'Requests handled',
  left: (count: number) => (count === 1 ? '1 left' : `${count} left`),
  done: 'Done',
  /** What can still be taken back, and the way to do it. */
  decided: (option: string) => `Decided on “${option}”`,
  replied: 'Replied',
  approved: 'Approved',
  commented: (name: string) => `Commented to ${name}`,
  undo: 'Undo',
  /** The choice whose time was over and that could not be sent, with why. */
  notDecided: (option: string, why: string) => `“${option}” could not be sent. ${why}`,
  notReplied: (why: string) => `The reply could not be sent. ${why}`,
  failedAfterLeave: (title: string, why: string) => `Answer to “${title}” — ${why}`,
  again: 'Send again',
  /** The request is not what it was when the choice was made. */
  changed: 'The request has changed since. Read it again.',
  gone: 'The request no longer waits for you.',
  /** The screen or the page went away before the choice was sent. */
  unsent: (title: string) => `Your choice on “${title}” was not sent. The request is still in the inbox.`,
  unsentMany: (count: number) => `${count} choices were not sent. The requests are still in the inbox.`,
  options: 'Options',
  addNote: 'Add a comment',
  dropNote: 'Remove the comment',
  note: 'Comment',
  noteHint: 'Comment (sent with the option you press)',
  reply: 'Reply',
  sendReply: 'Reply',
  skip: 'Skip',
  skipAbout: 'Leave it for last',
  /** At the end: how many, and what came of them. */
  handled: (count: number) => (count === 1 ? '1 request handled' : `${count} requests handled`),
  goesOn: (count: number) => (count === 1 ? 'Work that 1 waited with goes on' : `Work that ${count} waited with goes on`),
  count: (count: number) => String(count),
  tally: { decided: 'decided', putOff: 'put off', inTalk: 'wait for a reply', waiting: 'awaiting confirmation', failed: 'not sent', unknown: 'not known if it took effect' },
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    oneByOne: typeof oneByOne
  }
}

// The frame over the list of the inbox: one line for each kind of thing that went wrong.

export const inboxNotices = {
  unsent: (count: number) => (count === 1 ? '1 reply could not be sent' : `${count} replies could not be sent`),
  /** Leads to the first of the replies that could not be sent. */
  unknown: (count: number) => (count === 1 ? 'Not known if 1 reply took effect' : `Not known if ${count} replies took effect`),
  show: 'Show',
  /** In place of the lines, when there is room for one only. */
  kinds: (count: number) => `${count} kinds of notice`,
  /** After the first line, when there is no room for the others. */
  moreKinds: (count: number) => `${count} more kinds of notice`,
  about: 'Notices',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    inboxNotices: typeof inboxNotices
  }
}

// The words of a request that is put off: the menu with its times, and what a held request says. Loaded by the files that read them.
export const putOff = {
  /** The button that opens the menu, and what the menu asks. */
  button: 'Put off',
  row: (title: string) => `Put off ${title}`,
  menu: 'When it comes back',
  backAt: 'Back in the inbox',
  aboutAuthor: 'What its author sees',
  author: "The agent that sent it sees only when the hold ends, never why. Holds stay private on another node.",
  heldGroup: 'On hold',
  talkGroup: 'In talk',
  unread: 'New reply',
  waiting: 'Waiting for a reply',
  changed: 'Changed',
  choices: { hours: 'In 3 hours', tomorrow: 'Tomorrow morning', monday: 'Monday morning', open: 'No time' },
  today: (clock: string) => `today ${clock}`,
  tomorrow: (clock: string) => `tomorrow ${clock}`,
  /** Of a held request, where it is listed and where it is open. */
  heldUntil: (time: string) => `On hold until ${time}`,
  held: 'On hold',
  /** Of the open one, on the card over what its author wrote. */
  wasUntil: (time: string) => `Put off until ${time}`,
  was: 'Put off',
  takeBack: 'Take it back now',
  next: 'Next request',
  notPutOff: 'The request was not put off.',
  notTakenBack: 'The request was not taken back.',
} as const

// This file's area of the catalog, added to the type of the whole of it where it is written.
declare module '../words' {
  interface EnglishWords {
    putOff: typeof putOff
  }
}

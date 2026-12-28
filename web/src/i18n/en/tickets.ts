// The words of a ticket's priority. The web shows `set.notSent` alone: the others are here for the iPhone app, which takes its words from this file (TicketsWordsTests.swift, SetPriorityTests.swift).

export const tickets = {
  priorities: { highest: 'Highest', high: 'High', medium: 'Medium', low: 'Low', deferred: 'Deferred', unknown: 'A priority this page does not know', none: 'No priority' },
  // Setting a ticket's priority: the owner's decision, signed by this device and sent like any decision.
  set: {
    placeholder: 'Set the priority…',
    notSent: 'The priority could not be sent.',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    tickets: typeof tickets
  }
}

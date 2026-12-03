// The frame of every screen: the app’s own messages, the menu, the settings, the person, the time, and what shows while a page loads.

export const app = {
  name: 'Agency',
  loading: 'Loading…',
  replica: {
    staleCopy: (when: string, reason: string) => `Showing a copy of this team from ${when}. Its node could not be reached: ${reason}`,
    neverRead: (reason: string) => `This team’s node has not been read yet: ${reason}`,
  },
  /** What a failed call says, by kind (see `failureKind`); no sentence of the node is ever a part of it. `joined` puts a screen's own head before the kind's sentence, `advised` asks to try again after it. */
  failure: {
    unreachable: 'The node cannot be reached.',
    refused: 'The node did not give the answer.',
    other: 'The node could not answer just now.',
    advised: (sentence: string) => `${sentence} Try again in a moment.`,
    joined: (head: string, sentence: string) => `${head} ${sentence}`,
  },
  signInExpired: { message: 'Your sign-in expired. Reload to sign in again.', reload: 'Reload', nothingToShow: 'Nothing can be shown until you sign in again.' },
  pageLoad: {
    failed: 'This page could not be loaded.',
    tryAgain: 'Try again',
    newVersion: 'This page could not be loaded. A new version of Agency may have been installed, so what this tab has is out of date.',
    reload: 'Reload',
  },
} as const

export const nav = {
  label: 'Main menu',
  desk: 'Decisions',
  overview: 'Overview',
  people: 'Participants and work',
  org: 'Units',
  organization: 'Organization',
  section: (group: string) => `${group} pages`,
  costs: 'Costs',
  evaluation: 'Evaluation',
  live: 'Live',
  outcomes: 'Outcomes',
  settings: 'Settings',
  tickets: 'Tasks',
  talk: 'Talk',
} as const

export const settings = {
  theme: 'Theme',
  themeAuto: 'Auto',
  themeLight: 'Light',
  themeDark: 'Dark',
  language: 'Language',
} as const

export const person = {
  states: {
    working: 'Working',
    'needs-you': 'Waiting for you',
    waiting: 'Waiting for someone',
    idle: 'Idle',
    away: 'Away',
  },
} as const

export const time = {
  justNow: 'just now',
} as const

export const loading = {
  label: 'Loading…',
  failed: (what: string) => `Could not load ${what}.`,
  retryIn: (seconds: number) => `Trying again in ${seconds} s.`,
  retrying: 'Trying again…',
  tryAgain: 'Try again',
  what: { overview: 'the overview', people: 'participants and work' },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    app: typeof app
    nav: typeof nav
    settings: typeof settings
    person: typeof person
    time: typeof time
    loading: typeof loading
  }
}

// The frame of every screen: the app’s own messages, the menu, the settings, the person, the time, and what shows while a page loads.
import type { ReasonCode } from '../../api/clientApi'

export const app = {
  name: 'Agency',
  loading: 'Loading…',
  replica: {
    staleCopy: (when: string, reason: string) => `Showing a copy of this team from ${when}. Its node could not be reached: ${reason}`,
    neverRead: (reason: string) => `This team’s node has not been read yet: ${reason}`,
    // When the node gave a code for the failure, its sentence is the one of `reasonCodes`, and the node's own text is not drawn.
    staleCopyFor: (when: string, cause: string) => `Showing a copy of this team from ${when}. ${cause}`,
    neverReadFor: (cause: string) => `This team has not been read yet. ${cause}`,
  },
  /** Why a node could not give what another node holds, as each code of the protocol's list says it (docs/glossary.md, "Reason code"); each stands alone after the screen's own line. */
  reasonCodes: {
    couldNotReach: 'This node could not get an answer from the team’s node.',
    refused: 'The team’s node answered with an error.',
    notServed: 'The team’s node does not offer what was asked.',
    badAnswer: 'The team’s node gave an answer that could not be used.',
    notAsked: 'This node has not asked the team’s node yet.',
    unknown: 'The reason is not known.',
  } satisfies Record<ReasonCode, string>,
  // The line at the top of every screen: short, with no reason (the team's own notice gives that).
  notice: {
    copy: (when: string) => `A copy from ${when}`,
    unread: 'Not read yet',
    offline: 'The node cannot be reached',
  },
  unreachable: 'The node cannot be reached. Try again in a moment.',
  refused: 'The node did not give the answer.',
  couldNotAnswer: 'The node could not answer just now. Try again in a moment.',
  // What a failed write says after the screen's own sentence about what it was doing (`writeFailure` puts the two together): by what the node answered, never its own words but for a refusal.
  writeForbidden: 'The node does not allow this.',
  writeGone: 'It is no longer there. Open the page again to check.',
  writeTooLarge: 'This is too large for the node to take. Make it smaller.',
  writeBusy: 'The node is limiting how fast it takes this. Wait a moment, then try again.',
  writeNotAccepted: 'The node did not accept it.',
  writeRefused: (reason: string) => `The node did not accept it: “${reason}”`,
  writeFailure: (head: string, tail: string) => `${head} ${tail}`,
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
  desk: 'Inbox',
  org: 'Units',
  organization: 'Organization',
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
  unknown: 'Time not known',
} as const

export const loading = {
  label: 'Loading…',
  failed: (what: string, reason: string) => `Could not load ${what}: ${reason}`,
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

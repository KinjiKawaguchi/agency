// The frame of every screen: the app’s own messages, the menu, the settings, the person, the time, and what shows while a page loads.
import type { ReasonCode } from '../../api/clientApi'
import type { KnownRefusalCode } from '../../shared/refusalCode'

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
  // The reason of a refused write, in our words, for each code the node gives (docs/glossary.md, "Refusal code"); the node's own sentence is quoted only where there is no code to say.
  writeRefusal: {
    envelopeElsewhere: 'The decision was made for another org or team than the one it was sent to.',
    envelopeExpired: 'The decision is out of its time: it is too old, or too far ahead.',
    envelopeBeforeTeamHere: 'The decision was made before the team came to this node.',
    newerDecisionApplied: 'A priority set later for this task was already applied.',
    numberDateOutOfRange: 'The date of the number is more than a day ahead or more than ten years back.',
    budgetAboveLimit: 'The weekly budget is above the most the node takes.',
    observationsFull: 'The KPI already keeps as many numbers as it may.',
    budgetAlreadySet: 'The unit already has that weekly budget.',
    budgetNotSet: 'The unit has no weekly budget to remove.',
    kpiExists: 'The org already has a KPI with that id.',
    kpiUnchanged: 'The KPI is already as this change makes it.',
    kpiStillAimed: 'A team still has an aim at the KPI.',
    kpiStillTargeted: 'A unit still has the KPI as a target.',
    kpiUnlisted: 'The org does not list that KPI.',
    planMissing: 'The team has no plan, so it has no aims.',
    aimMissing: 'The team has no such aim.',
    aimExists: 'The team already has that aim.',
    aimsFull: 'The team already has as many aims as it may.',
    targetExists: 'The unit already has that target.',
    targetsFull: 'The org already has as many targets as it may.',
    targetMissing: 'The unit has no such target.',
    deviceKeyRevoked: 'This browser’s key was removed from an org of your account, so it cannot be added again. Make a new key for this browser and ask with that.',
    teamMovedAway: 'The team now runs on another node, so this node no longer takes decisions for it.',
    claimEmailIsOwner: 'That address is the node owner’s.',
    claimEmailIsGuest: 'That address already belongs to a guest.',
    signInAgain: 'Your sign-in expired. Reload to sign in again.',
    deviceNotListed: 'This browser’s key is not listed for your account in this org, so the node does not take what it signs.',
    signatureDoesNotMatch: 'The signature does not match this browser’s key, so the node did not take it.',
  } satisfies Record<KnownRefusalCode, string>,
  writeFailure: (head: string, tail: string) => `${head} ${tail}`,
  signInExpired: { message: 'Your sign-in expired. Reload to sign in again.', reload: 'Reload', nothingToShow: 'Nothing can be shown until you sign in again.' },
  pageLoad: {
    /** The Android app's words take this one too (android/tools/org-words.mjs, talk-words.mjs). */
    failed: 'This page could not be loaded.',
    partFailed: 'This part could not be loaded.',
    unreachable: 'Cannot connect to the home node.',
    again: 'Load again',
    updated: 'A new version is installed.',
    reload: 'Reload',
    reloadMayClear: 'Reloading may clear what you are typing.',
  },
} as const

export const nav = {
  label: 'Main menu',
  fold: 'Fold the menu',
  unfold: 'Open the menu',
  /** The last row under an entry: it brings more of what waits there, in place. */
  rest: (count: number) => `${count} more`,
  fewer: 'Show fewer',
  desk: 'Inbox',
  org: 'Units',
  organization: 'Organization',
  settings: 'Settings',
  latency: 'Latency',
  /** The person's own menu, where their name could not be read. */
  account: 'Account',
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
  /** "3 hours ago", "in 2 days": `size` is how many, and `written` the same with its digits grouped. */
  fromNow: (size: number, written: string, unit: 'minute' | 'hour' | 'day', isPast: boolean): string => {
    const span = `${written} ${unit}${size === 1 ? '' : 's'}`
    return isPast ? `${span} ago` : `in ${span}`
  },
  unknown: 'Time not known',
  yesterday: 'Yesterday',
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

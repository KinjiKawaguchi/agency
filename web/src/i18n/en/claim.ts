// Claiming a seat from a link.

/** A sentence as it is drawn: plain text, and the names in it in bold. The order of the pieces is the language's own. */
export type SentencePart = string | { strong: string }

export const claim = {
  brand: 'Agency',
  title: 'Take your seat',
  working: 'Making the key of this browser and taking the seat…',
  noCode: 'This page needs the link you were sent. Open that link again.',
  unsupported: 'This browser cannot make the key your decisions are signed with. Use a current Chrome, Edge, Firefox, or Safari, over https.',
  keyFailed: (reason: string) => `The key of this browser could not be made: ${reason}`,
  waitingTitle: 'Tell this code to the person who invited you',
  waitingSeat: (seat: string, org: string): SentencePart[] => ['You are taking “', { strong: seat }, '” in ', { strong: org }],
  waitingGoesOn: 'This page moves on by itself once they confirm',
  codeLabel: 'Pairing code of this browser',
  compare: 'If the code they see differs in any character, stop: close this page and tell them.',
  inTitle: 'You’re in',
  inLead: (seat: string, org: string): SentencePart[] => ['You now take “', { strong: seat }, '” in ', { strong: org }, '. Your decisions are signed with the key of this browser.'],
  toDesk: 'Open Decisions',
  problems: {
    unknown: 'This link is not valid, or it was already used. Ask the person who invited you for a new one.',
    expired: 'This link has expired. Ask the person who invited you for a new one.',
    'other-email': 'This link was made for another address. Sign out, then sign in with the address it was sent to.',
    taken: 'This seat, or the key of this browser, is already taken. Ask the person who invited you.',
    mismatch: 'The node holds another key than the one this browser made, so the code cannot be compared. Stop here: close this page and tell the person who invited you.',
    'signed-out': 'Your sign-in ended. Reload to sign in again.',
    unreachable: 'The node cannot be reached. Try again in a moment.',
    failed: (reason: string) => `The seat could not be taken: ${reason}`,
  },
  /** The same, when the page has no sign-out to offer (the node says it has none, or has not said): it does not tell the person to use a control that is not there. */
  otherEmailWithoutSignOut: 'This link was made for another address. Sign in with the address it was sent to.',
  signOut: 'Sign out',
  tryAgain: 'Try again',
  reload: 'Reload',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    claim: typeof claim
  }
}

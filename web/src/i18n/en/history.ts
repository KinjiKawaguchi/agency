// The change history screen.

export const history = {
  org: 'Organization',
  noOrgs: 'You are in no organization.',
  loading: 'Asking the node…',
  unavailable: 'This node does not report the history yet.',
  empty: 'The node keeps no change of this org.',
  /** What the search looks through. */
  through: 'Changes, signer or number',
  /** One version of the org definition, as a screen names it. */
  number: (number: number) => `#${number}`,
  signedBy: (key: string) => `by ${key}`,
  signerUnknown: 'Who made the change is unknown',
  aboutSignature: 'About the signature',
  valid: 'The node checked the signature, and it is valid.',
  /** The name of the ⓘ at the end of a line. */
  more: (what: string) => `Why: ${what}`,
  invalid: { what: 'The signature is not valid', why: 'It was changed after it was signed, or was signed with a key that may not change the org.' },
  notChecked: { what: 'The signature was not checked', why: 'The change before it is not kept on this node, so there was nothing to check it against.' },
  fork: { what: 'It does not follow the change before it', why: 'It was made from something else than the change before it: the history forks here.' },
  countedFrom: { what: (number: number) => `Everything changed since #${number}`, why: 'The changes between are not kept on this node, so they are listed here together.' },
  notKept: { what: (from: number, to: number) => (from === to ? `No record of #${to}` : `No record of #${from} to #${to}`), why: 'This node does not keep them.' },
  noChanges: 'No change is listed.',
  moreChanges: (count: number) => `${count} more`,
  /** The filter over the changes, and what tells one kind from another. */
  kind: 'Kind of change',
  all: 'All',
  kinds: { added: 'Added', changed: 'Changed', removed: 'Removed' },
  /** What a change is about, beside its name. */
  subjects: {
    org: 'Organization',
    root: 'Root key',
    recoveryKey: 'Recovery key',
    sequencerKey: 'Sequencer key',
    unitKey: 'Delegation',
    revokedKeys: 'Keys',
    member: 'Member',
    device: 'Browser or app',
    department: 'Department',
    team: 'Team',
    weeklyBudget: 'Weekly budget',
    kpi: 'KPI',
    seat: 'Seat',
    externalParty: 'External party',
    agent: 'Agent',
    node: 'Node',
  },
  /** In the place of a name: the node knows of no one who holds the recovery key. */
  usedRecovery: 'Signed with the recovery key',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    history: typeof history
  }
}

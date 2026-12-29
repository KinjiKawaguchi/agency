// The change history screen.

export const history = {
  org: 'Organization',
  loading: 'Asking the node…',
  unavailable: 'This node does not report the history yet.',
  empty: 'The node keeps no change of this org.',
  /** What the search looks through. */
  through: 'Name, team or who changed it',
  today: 'Today',
  yesterday: 'Yesterday',
  /** One version of the org definition, as a screen names it. */
  number: (number: number) => `#${number}`,
  signedBy: (key: string) => `by ${key}`,
  signerUnknown: 'Who made the change is unknown',
  /** The ⓘ beside the number: the key that signed, and the node's own sentences. */
  record: 'What the node recorded',
  /** The ⓘ beside an agent's name, with what the agent wrote that it was asked. */
  asked: 'What the agent was asked',
  /** Under it: the node did not see the asking. */
  askedBy: 'The agent wrote this itself.',
  valid: 'The node checked the signature, and it is valid.',
  /** The name of the ⓘ at the end of a line. */
  more: (what: string) => `Why: ${what}`,
  invalid: { what: 'The signature is not valid', why: 'It was changed after it was signed, or was signed by someone who may not change the organization. If you do not know why, tell whoever runs the node.' },
  notChecked: { what: 'The signature cannot be checked', why: 'The change before it is not kept on this node, so there was nothing to check it against.' },
  fork: { what: 'It does not follow the change before it', why: 'It was made from something else than the change before it: the history forks here.' },
  countedFrom: { what: (number: number) => `Everything changed since #${number}`, why: 'The changes between are not kept on this node, so they are listed here together.' },
  notKept: { what: (from: number, to: number) => (from === to ? `No record of #${to}` : `No record of #${from} to #${to}`), why: 'These changes never reached this node.', summedUp: (number: number) => `What they changed is listed together at #${number}.` },
  noChanges: 'Nothing changed',
  /** The first entry a node keeps, when it is not the first of all. */
  nothingBefore: 'Nothing from before this is kept on this node, so what changed is not known.',
  moreChanges: (count: number) => `${count} more`,
  /** The filter over the changes, and what tells one kind from another. */
  kind: 'Kind of change',
  all: 'All',
  kinds: { added: 'Added', changed: 'Changed', removed: 'Removed' },
  /** What was done, after the name of what it was done to: with the space before it. */
  done: {
    usual: { added: ' added', changed: ' changed', removed: ' removed' },
    org: { added: ' created', changed: ' changed', removed: ' removed' },
    unitKey: { added: ': delegation added', changed: ': delegation changed', removed: ': delegation removed' },
    revokedKeys: { added: ' no longer revoked', changed: ' changed', removed: ' revoked' },
    weeklyBudget: { added: ': weekly budget set', changed: ': weekly budget changed', removed: ': weekly budget removed' },
  },
  /** The same where the node says what became of it. A name is another's own words, so it stands in quotation marks. */
  became: {
    budgetSet: (usd: string) => `: weekly budget set to $${usd}`,
    budgetChanged: (usd: string) => `: weekly budget changed to $${usd}`,
    movedUnder: (unit: string) => ` moved under “${unit}”`,
    movedTo: (unit: string) => ` moved to “${unit}”`,
    movedToNode: (node: string) => ` moved to the node “${node}”`,
    placedOnNode: (node: string) => ` placed on the node “${node}”`,
    addedAsAnswerer: ' added as “Answers only”',
    role: { answerer: ' changed to “Answers only”', member: ' is no longer “Answers only”' },
    root: { newKey: ' replaced by a new one', recoveryStarted: ': recovery started', recoveryCancelled: ': recovery cancelled' },
  },
  /** What a change is about: small beside its name, or in the place of a name. */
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

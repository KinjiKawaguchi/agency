// The members screen.

export const members = {
  org: 'Organization',
  noOrgs: 'You are in no organization.',
  loading: 'Asking the node…',
  unavailable: 'This node does not report members yet.',
  members: 'People',
  noMembers: 'This org has no members.',
  roles: { member: 'Member', answerer: 'Answers only' },
  hosted: 'Hosted by this node',
  hostedSignIn: { set: 'A sign-in is set', unset: 'No sign-in is set yet' },
  noDevices: 'No device yet.',
  device: (label: string, kind: string, added: string) => `${label}, ${kind}, added ${added}`,
  keyKinds: { ed25519: 'browser or CLI key', p256: 'phone or app key' },
  department: (id: string) => `Department ${id}`,
  seats: 'Open seats',
  noSeats: 'No seat is open.',
  externals: 'External parties',
  noExternals: 'The org has no external party.',
  askAbout: (topics: string) => `Ask about: ${topics}`,
  noTopics: 'Nothing to ask about is stated.',
  answeredBy: (names: string) => `Answered by ${names}`,
  ownerAnswers: 'The team’s owner answers.',
  held: 'Waiting for the root key',
  heldLead: 'These changes reached this node and wait for its owner to sign them:',
  noneHeld: 'Nothing waits for the root key.',
  heldAt: (what: string, when: string) => `${what}, received ${when}`,
  source: (path: string) => `The same numbers an agent reads: GET ${path}.`,
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    members: typeof members
  }
}

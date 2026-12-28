// The members screen.

export const members = {
  org: 'Organization',
  noOrgs: 'You are in no organization.',
  loading: 'Asking the node…',
  unavailable: 'This node does not report members yet.',
  members: 'People',
  agents: 'Agents',
  /** The switch between the two, for a screen reader. */
  kind: 'Who is listed',
  through: 'Name or unit',
  noMembers: 'This org has no members.',
  noAgents: 'This org has no agents.',
  /** The filter by how one stands in the org (docs/glossary.md, "Standing"). */
  standing: 'Standing',
  all: 'All',
  standings: { joined: 'Joined', noAddress: 'Email not set', notJoined: 'Not joined', outside: 'Outside' },
  answersOnly: 'Answers only',
  hosted: 'Hosted by this node',
  signIn: { set: 'A sign-in is set', unset: 'No sign-in is set yet', about: 'About the sign-in', why: 'This member cannot sign in yet: this node has no email address for them. An administrator of the node sets it.' },
  noDevices: 'No browser or app yet.',
  device: (label: string, kind: string, added: string) => `${label}, ${kind}, added ${added}`,
  keyKinds: { ed25519: 'browser or CLI key', p256: 'phone or app key' },
  department: (id: string) => `Department ${id}`,
  about: (name: string) => `About ${name}`,
  askAbout: (topics: string) => `Ask about: ${topics}`,
  noTopics: 'Nothing to ask about is stated.',
  answeredBy: (names: string) => `Answered by ${names}`,
  ownerAnswers: 'The team’s owner answers.',
  held: 'Waiting for the root key',
  aboutHeld: 'About the changes that wait',
  heldLead: 'These changes reached this node and wait for its owner to sign them.',
  heldAt: (what: string, when: string) => `${what}, received ${when}`,
  claims: {
    code: 'Pairing code on their screen',
    aboutCode: 'About the pairing code',
    compare: 'It shows that this is the person you invited. Refuse if even one character differs.',
    aboutJoining: 'About joining',
    joining: 'Once approved, this person is a member of the org and can answer the requests addressed to them.',
    confirm: 'Approve',
    reject: 'Refuse',
    failed: 'This could not be sent.',
    unread: 'The people waiting for approval could not be read.',
    onMac: 'Check on the Mac',
  },
  /** The button of a seat's row, which opens the form that makes the claim link. */
  invite: (seat: string) => `Invite ${seat}`,
  link: {
    make: 'Create claim link',
    email: 'Email address',
    copy: 'Copy',
    send: 'Send this link to the person.',
    once: 'It is shown only now: once closed, it cannot be seen again, and you invite the person again. It works once, for seven days.',
    failed: 'The link could not be created.',
    emailInvalid: 'This is not an email address.',
    localOnly: 'This link opens only on the machine the node runs on.',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    members: typeof members
  }
}

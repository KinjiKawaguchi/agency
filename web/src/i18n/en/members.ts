// The members screen.
import type { Around } from './around'

export const members = {
  org: 'Organization',
  loading: 'Asking the node…',
  unavailable: 'This node does not report members yet.',
  members: 'People',
  agents: 'Agents',
  /** The switch between the two, for a screen reader. */
  kind: 'Who is listed',
  through: 'Name or unit',
  department: (id: string) => `Department ${id}`,
  fullWay: 'Full team path',
  noMembers: 'This org has no members.',
  noAgents: 'This org has no agents.',
  /** The filter by how one stands in the org (docs/glossary.md, "Standing"). */
  standing: 'Standing',
  /** What an agent is doing: the name of the filters by it. */
  state: 'State',
  all: 'All',
  standings: { joined: 'Joined', noAddress: 'Email not set', notJoined: 'Not joined', outside: 'Outside' },
  answersOnly: 'Answers only',
  you: 'You',
  /** What one heads: the unit they are in, or others besides it. */
  heads: { own: 'Head', also: (unit: string) => `Also heads ${unit}`, alsoMany: (count: number) => `Also heads ${count} others` },
  signsWith: 'Browsers and apps that sign',
  noDevices: 'No browser or app',
  thisBrowser: 'This browser',
  added: (ago: string) => `Added ${ago}`,
  deviceAge: (size: number, unit: 'week' | 'month', isPast: boolean) => {
    const span = `${size.toLocaleString('en')} ${unit}${size === 1 ? '' : 's'}`
    return isPast ? `${span} ago` : `in ${span}`
  },
  keyKinds: { ed25519: 'browser or CLI key', p256: 'phone or app key' },
  addedNow: 'Added just now',
  signIn: { unset: 'Cannot sign in yet', about: 'About the sign-in', why: 'No email address to sign in with is set for this member. Once an administrator of this node sets it, they can sign in.' },
  units: 'the units',
  about: (name: string) => `About ${name}`,
  askAbout: (topics: readonly string[]) => `Ask about: ${topics.join(', ')}`,
  noTopics: 'Nothing to ask about is stated.',
  /** Who answers until a seat is taken, and who asks someone outside. */
  answers: { seat: (name: string, who: string) => `Until ${name} joins, ${who} answers for them.`, outside: (name: string, who: string) => `${name} is not a member of the org: ${who} asks them and answers.` },
  names: (names: readonly string[]) => names.join(', '),
  owner: 'the team’s owner',
  held: 'Waiting for the root key',
  /**
   * A change of a device that waits, around the name of its person. Every other change is said in the words of `rootChanges`. Somebody chose the name of the device, so it stands in quotes and
   * never reads as a part of the sentence; `id` tells two of one name apart and stands outside them.
   */
  heldDevice: {
    add: (device: string): Around => ['Add ', `’s browser or app “${device}”`],
    remove: (device: string, id?: string): Around => ['Remove ', `’s “${device}”${id === undefined ? '' : ` (${id})`}`],
    rename: (device: string, label: string, id?: string): Around => ['Rename ', `’s “${device}”${id === undefined ? '' : ` (${id})`} to “${label}”`],
  },
  heldWaits: 'Waits for approval on the machine that runs this node',
  aboutHeld: 'About the change that waits',
  heldWhy: (org: string, when: string) => `It takes effect in ${org} once it is approved there. Received: ${when}.`,
  claims: {
    wants: (seat: string) => `Wants to join as ${seat}`,
    code: 'Does their screen show this code?',
    aboutCode: 'About the pairing code',
    compare: 'It shows that this is the person you invited. Refuse if even one character differs.',
    aboutJoining: 'About joining',
    joining: (org: string) => `Once approved, this person is a member of ${org} and can answer the requests addressed to them.`,
    confirm: 'Approve',
    reject: 'Refuse',
    failed: 'This could not be sent',
    unread: 'The people waiting for approval could not be read.',
    onMac: 'Check on the Mac',
    checkPrompt: 'Check the approval prompt',
    thenJoins: 'They join once it is approved on the machine that has the organization’s key.',
    /** What became of one that waits no longer, on its card. */
    answered: { confirmed: 'Approved', rejected: 'Refused', gone: 'No longer waiting' },
  },
  /** The button of a seat's row, which opens the form that makes the claim link. */
  invite: (seat: string) => `Invite ${seat}`,
  link: {
    make: 'Invite',
    email: 'Their email address',
    copy: 'Copy the link',
    send: 'Send this link to them',
    about: 'About the link',
    why: 'It is not sent by email for you.',
    once: 'It is shown only now, and cannot be seen again once this is closed. If you close it before you send it, invite them again. It works once and expires after 7 days.',
    wrong: { invalid: 'This is not an email address', claimEmailIsOwner: 'This is the address of the node’s administrator', claimEmailIsGuest: 'This address already belongs to a guest', failed: 'The claim link could not be made' },
    localOnly: 'This link opens only on the machine the node runs on.',
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    members: typeof members
  }
}

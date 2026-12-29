// Changes held for the signature of the root key, as the inbox and the budget of a unit tell them.
// A file of its own with no runtime import, so that the word generator of the desktop can read it.
import type { HeldChangeWords } from '../heldWords'
import type { Around } from './around'

export const rootChanges = {
  label: 'Changes waiting for the root key',
  title: (count: number) => (count === 1 ? '1 change waits for the root key’s signature.' : `${count} changes wait for the root key’s signature.`),
  item: (what: string, org: string, when: string) => `${what} (${org}, asked ${when})`,
  unknownChange: 'A change this page cannot describe',
  addMember: (label: string, member: string) => `Add member ${label} (${member})`,
  /** The same as a title, where the member's id is said beside it. */
  addMemberTitle: (label: string) => `Add ${label} to the organization`,
  addDevice: (label: string, member: string) => `Add device ${label} for ${member}`,
  removeDevice: (device: string, member: string) => `Remove device ${device} of ${member}`,
  renameDevice: (device: string, label: string, member: string) => `Rename device ${device} of ${member} to ${label}`,
  command: ['Sign them together on the root key’s node: run ', ' there.'] satisfies Around,
  /** English shows the node's own English for the kinds beyond the four above; only a language that words them has these. */
  held: undefined as HeldChangeWords | undefined,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    rootChanges: typeof rootChanges
  }
}

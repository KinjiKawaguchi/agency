// The question before a device is removed, and what became of the removal. Loaded with the question, when the button is pressed (areas/deviceRemoval.ts).
import type { Around } from './around'

export const deviceRemoval = {
  title: (label: string) => `Remove ${label}?`,
  body: (label: string, code: string) => `${label} (pairing code ${code}) can never sign again.`,
  fromOrgs: (orgs: string) => `It is removed from ${orgs}.`,
  thisDevice: 'This is the device you are using. After it is removed, this browser can no longer sign with this key, and the key cannot be added again. The browser then makes a new key, which has to be added as a new device.',
  removedThis: 'This device is removed. This browser made a new key, which is not added yet: ask to add it on this screen to decide from this browser again.',
  newKeyFailed: (reason: string) => `The device is removed, but this browser could not make a new key: ${reason}`,
  confirm: 'Remove this device',
  cancel: 'Cancel',
  removing: 'Removing…',
  removed: (label: string) => `${label} is removed. It can never sign again.`,
  queuedOther: (count: number, isAtLeast: boolean, label: string) => `${isAtLeast ? 'At least ' : ''}${count === 1 ? '1 decision is' : `${count} decisions are`} saved, not delivered. Any that ${label} signed will be refused once it is removed.`,
  queuedHere: (count: number, isAtLeast: boolean) => `${isAtLeast ? 'At least ' : ''}${count === 1 ? '1 decision is' : `${count} decisions are`} saved, not delivered. The ones made in this browser will be refused once it is removed.`,
  signedBy: (count: number, isAtLeast: boolean, label: string) => `${isAtLeast ? 'At least ' : ''}${count === 1 ? '1 decision' : `${count} decisions`} saved, not delivered ${count === 1 ? 'was' : 'were'} signed by ${label}. The node will refuse ${count === 1 ? 'it' : 'them'} once ${label} is removed.`,
  signedHere: (count: number, isAtLeast: boolean) => `${isAtLeast ? 'At least ' : ''}${count === 1 ? '1 decision' : `${count} decisions`} saved, not delivered ${count === 1 ? 'was' : 'were'} signed in this browser. The node will refuse ${count === 1 ? 'it' : 'them'} once this device is removed.`,
  notRecordedBy: (count: number, isAtLeast: boolean, label: string) => `For ${isAtLeast ? 'at least ' : ''}${count} of the decisions saved, not delivered, the signer is not recorded. Any that ${label} signed will be refused once it is removed.`,
  notRecordedHere: (count: number, isAtLeast: boolean) => `For ${isAtLeast ? 'at least ' : ''}${count} of the decisions saved, not delivered, the signer is not recorded. Any made in this browser will be refused once it is removed.`,
  removedFrom: (label: string, orgs: string) => `${label} is removed from ${orgs}. It can never sign there again.`,
  failed: 'Could not remove the device.',
  handedOn: 'Handed to the root key’s node. The list shows it once this node has caught up.',
  notKnown: 'The node’s answer did not come back, so it is not known whether the removal took effect. The list shows the devices as they are now.',
  pendingRoot: ['Removal sent here; it takes effect once the root key’s node signs it: run ', ' there.'] satisfies Around,
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    deviceRemoval: typeof deviceRemoval
  }
}
